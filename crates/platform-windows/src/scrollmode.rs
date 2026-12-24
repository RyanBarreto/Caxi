//! Windows side of keyboard scrolling: delivering wheel movement and the small
//! on-screen speed indicator.

use caxi_core::raster::{BoxStyle, Mask};
use caxi_core::{Rect, Rgb};
use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, PostMessageW, SetCursorPos, WindowFromPoint, WM_MOUSEHWHEEL, WM_MOUSEWHEEL,
};

use crate::gdi::{scale_at, work_area_at, Font, Layered, TextDc};
use crate::keymap::{point_lparam, wheel_wparam};

/// Posts wheel messages to the window under `point`. The pointer does not move
/// and the focus does not change.
pub fn post_wheel(point: (i32, i32), dx: i32, dy: i32) {
    unsafe {
        let hwnd = WindowFromPoint(POINT {
            x: point.0,
            y: point.1,
        });
        if hwnd.is_invalid() {
            return;
        }
        let lp = LPARAM(point_lparam(point.0, point.1));
        if dy != 0 {
            let _ = PostMessageW(hwnd, WM_MOUSEWHEEL, WPARAM(wheel_wparam(dy)), lp);
        }
        if dx != 0 {
            let _ = PostMessageW(hwnd, WM_MOUSEHWHEEL, WPARAM(wheel_wparam(dx)), lp);
        }
    }
}

/// Real wheel input: needs the pointer over the area, so it is moved there and
/// put back by [`WheelInput::restore`].
#[derive(Default)]
pub struct WheelInput {
    saved: Option<POINT>,
}

impl WheelInput {
    pub fn send(&mut self, point: (i32, i32), dx: i32, dy: i32) {
        unsafe {
            if self.saved.is_none() {
                let mut p = POINT::default();
                if GetCursorPos(&mut p).is_ok() {
                    self.saved = Some(p);
                }
            }
            let _ = SetCursorPos(point.0, point.1);
            let wheel = |flags, data: i32| INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: data as u32,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            let mut inputs = Vec::with_capacity(2);
            if dy != 0 {
                inputs.push(wheel(MOUSEEVENTF_WHEEL, dy));
            }
            if dx != 0 {
                inputs.push(wheel(MOUSEEVENTF_HWHEEL, dx));
            }
            if !inputs.is_empty() {
                SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            }
        }
    }

    pub fn restore(&mut self) {
        if let Some(p) = self.saved.take() {
            unsafe {
                let _ = SetCursorPos(p.x, p.y);
            }
        }
    }
}

impl Drop for WheelInput {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Discreet pill at the bottom of the screen showing the speed (and state).
pub struct Indicator {
    win: Layered,
    font: Font,
    dc: TextDc,
    scale: f32,
    /// Work area the pill is centred in.
    area: Rect,
    /// Opacity currently on screen (0 = hidden). Avoids repeating identical updates.
    shown_alpha: u8,
}

impl Indicator {
    pub fn new(anchor: (i32, i32)) -> Result<Self> {
        let scale = scale_at(anchor.0, anchor.1);
        let area = work_area_at(anchor.0, anchor.1);
        let win = Layered::new(Self::bounds(area, scale, 0))?;
        Ok(Self {
            win,
            font: Font::new((14.0 * scale).round() as i32, 600),
            dc: TextDc::new(),
            scale,
            area,
            shown_alpha: 0,
        })
    }

    /// Bottom centre of the work area, at least 380 logical pixels wide and
    /// wider when the (translated) text needs it.
    fn bounds(area: Rect, scale: f32, text_width: i32) -> Rect {
        let w = ((380.0 * scale) as i32)
            .max(text_width + (32.0 * scale) as i32)
            .min(area.width());
        let h = (34.0 * scale) as i32;
        let x = area.left + (area.width() - w) / 2;
        let y = area.bottom - h - (28.0 * scale) as i32;
        Rect::new(x, y, x + w, y + h)
    }

    pub fn show(&mut self, text: &str, dimmed: bool) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let (tw, th) = self.dc.measure(&self.font, &wide);
        let wanted = Self::bounds(self.area, self.scale, tw);
        if wanted.width() != self.win.bounds.width() {
            // On failure the old window is kept and the text is clipped.
            match Layered::new(wanted) {
                Ok(win) => self.win = win,
                Err(e) => log::warn!("could not resize the scroll indicator: {e}"),
            }
        }
        let (w, h) = (self.win.bounds.width(), self.win.bounds.height());
        let mask = self.dc.mask(&self.font, &wide, tw, th);
        let mut canvas = self.win.canvas();
        canvas.clear();
        canvas.draw_box(
            0,
            0,
            w,
            h,
            &BoxStyle {
                bg: Rgb::new(0x1F, 0x23, 0x28),
                bg_alpha: 0.82,
                border: Rgb::new(0xFF, 0xFF, 0xFF),
                border_alpha: 0.18,
                border_px: self.scale.round().max(1.0),
                radius: h as f32 / 2.0,
            },
        );
        canvas.draw_mask(
            ((w - tw) / 2).max(0),
            ((h - th) / 2).max(0),
            &Mask {
                w: tw,
                h: th,
                data: &mask,
            },
            if dimmed {
                Rgb::new(0xB0, 0xB6, 0xBE)
            } else {
                Rgb::new(0xFF, 0xFF, 0xFF)
            },
            1.0,
        );
        self.win.present();
        self.shown_alpha = 255;
    }

    /// Changes only the opacity of what is already drawn (one step of the
    /// fade-out). `0` hides the window.
    pub fn set_opacity(&mut self, alpha: u8) {
        if alpha == self.shown_alpha {
            return;
        }
        if alpha == 0 {
            self.win.hide();
        } else {
            self.win.present_alpha(alpha);
        }
        self.shown_alpha = alpha;
    }

    /// Hides the indicator immediately (no fade).
    pub fn hide(&mut self) {
        self.set_opacity(0);
    }

    pub fn is_shown(&self) -> bool {
        self.shown_alpha != 0
    }

    /// Fully visible (not hidden, not mid-fade).
    pub fn is_opaque(&self) -> bool {
        self.shown_alpha == 255
    }
}
