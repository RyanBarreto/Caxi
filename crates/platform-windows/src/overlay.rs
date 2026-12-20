//! The hint overlay: one layered window around all labels, drawn with real
//! per-pixel alpha from the user's [`Appearance`]. It never takes focus and
//! never reads input: keys arrive through `keyhook`.

use caxi_core::raster::{BoxStyle, Mask};
use caxi_core::{Appearance, Rect};
use windows::core::Result;

use crate::gdi::{scale_at, virtual_screen, Font, Layered, TextDc};

/// Typed characters are drawn this much fainter than the remaining ones.
const TYPED_FADE: f32 = 0.35;

struct Label {
    /// Box position relative to the window.
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text: String, // uppercase
    text_off: (i32, i32),
    text_w: i32,
    text_h: i32,
    mask: Vec<u8>,
    /// Pixel width of each prefix of `text` (index = number of typed chars).
    prefix_w: Vec<i32>,
    scale: f32,
    visible: bool,
}

pub struct Overlay {
    win: Layered,
    labels: Vec<Label>,
    typed: usize,
    appearance: Appearance,
}

impl Overlay {
    /// Creates and shows the overlay. `items` are (element rectangle, label).
    pub fn show(items: Vec<(Rect, String)>, appearance: &Appearance) -> Result<Self> {
        let screen = virtual_screen();
        let dc = TextDc::new();
        let mut fonts: Vec<(i32, Font)> = Vec::new();

        struct Placed {
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            text: String,
            off: (i32, i32),
            tw: i32,
            th: i32,
            mask: Vec<u8>,
            prefix_w: Vec<i32>,
            scale: f32,
        }
        let mut placed: Vec<Placed> = Vec::with_capacity(items.len());
        for (rect, label) in &items {
            let (cx, cy) = rect.center();
            let scale = scale_at(cx, cy);
            let m = appearance.metrics(scale);
            let idx = match fonts.iter().position(|(px, _)| *px == m.font_px) {
                Some(i) => i,
                None => {
                    fonts.push((m.font_px, Font::new(m.font_px, appearance.font_weight)));
                    fonts.len() - 1
                }
            };
            let font = &fonts[idx].1;
            let text = label.to_uppercase();
            let wide: Vec<u16> = text.encode_utf16().collect();
            let (tw, th) = dc.measure(font, &wide);
            let (bw, bh) = m.box_size(tw, th);
            let pad = m.padding.max(2);
            // Top-left of the element, nudged inside, kept on the desktop.
            let x = (rect.left + pad).clamp(screen.left, (screen.right - bw).max(screen.left));
            let y = (rect.top + pad).clamp(screen.top, (screen.bottom - bh).max(screen.top));
            let mask = dc.mask(font, &wide, tw, th);
            let prefix_w = (0..=wide.len())
                .map(|n| dc.measure(font, &wide[..n]).0)
                .collect();
            placed.push(Placed {
                x,
                y,
                w: bw,
                h: bh,
                text,
                off: m.text_offset(),
                tw,
                th,
                mask,
                prefix_w,
                scale,
            });
        }

        // Window = bounding box of the labels (keeps the bitmap small).
        let mut b = Rect::new(i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for p in &placed {
            b = Rect::new(
                b.left.min(p.x),
                b.top.min(p.y),
                b.right.max(p.x + p.w),
                b.bottom.max(p.y + p.h),
            );
        }
        if placed.is_empty() {
            b = Rect::new(0, 0, 1, 1);
        }
        let win = Layered::new(b)?;
        let labels = placed
            .into_iter()
            .map(|p| Label {
                x: p.x - win.bounds.left,
                y: p.y - win.bounds.top,
                w: p.w,
                h: p.h,
                text: p.text,
                text_off: p.off,
                text_w: p.tw,
                text_h: p.th,
                mask: p.mask,
                prefix_w: p.prefix_w,
                scale: p.scale,
                visible: true,
            })
            .collect();
        let mut o = Self {
            win,
            labels,
            typed: 0,
            appearance: appearance.clone(),
        };
        o.render();
        Ok(o)
    }

    pub fn hwnd(&self) -> windows::Win32::Foundation::HWND {
        self.win.hwnd()
    }

    /// Keeps the labels above the menu they belong to (see [`Layered::raise`]).
    pub fn raise(&self) {
        self.win.raise();
    }

    /// Updates which labels are shown and how much of each was typed.
    pub fn set_progress(&mut self, typed: &str, visible_indices: &[usize]) {
        self.typed = typed.chars().count();
        self.labels.iter_mut().for_each(|l| l.visible = false);
        for &i in visible_indices {
            if let Some(l) = self.labels.get_mut(i) {
                l.visible = true;
            }
        }
        self.render();
    }

    fn render(&mut self) {
        let a = &self.appearance;
        let typed = self.typed;
        let mut canvas = self.win.canvas();
        canvas.clear();
        for l in self.labels.iter().filter(|l| l.visible) {
            let m = a.metrics(l.scale);
            canvas.draw_box(
                l.x,
                l.y,
                l.w,
                l.h,
                &BoxStyle {
                    bg: a.bg_color,
                    bg_alpha: a.bg_alpha(),
                    border: a.border_color,
                    border_alpha: a.border_alpha(),
                    border_px: m.border_px,
                    radius: m.radius,
                },
            );
            let (tx, ty) = (l.x + l.text_off.0, l.y + l.text_off.1);
            let n = typed.min(l.text.chars().count());
            if n == 0 {
                canvas.draw_mask(
                    tx,
                    ty,
                    &Mask {
                        w: l.text_w,
                        h: l.text_h,
                        data: &l.mask,
                    },
                    a.text_color,
                    a.text_alpha(),
                );
            } else {
                let split = l.prefix_w[n.min(l.prefix_w.len() - 1)].clamp(0, l.text_w);
                let (mut left, mut right) = (l.mask.clone(), l.mask.clone());
                for row in 0..l.text_h {
                    for col in 0..l.text_w {
                        let i = (row * l.text_w + col) as usize;
                        if col < split {
                            right[i] = 0;
                        } else {
                            left[i] = 0;
                        }
                    }
                }
                canvas.draw_mask(
                    tx,
                    ty,
                    &Mask {
                        w: l.text_w,
                        h: l.text_h,
                        data: &left,
                    },
                    a.text_color,
                    a.text_alpha() * TYPED_FADE,
                );
                canvas.draw_mask(
                    tx,
                    ty,
                    &Mask {
                        w: l.text_w,
                        h: l.text_h,
                        data: &right,
                    },
                    a.text_color,
                    a.text_alpha(),
                );
            }
        }
        self.win.present();
    }
}
