//! Software rasteriser for label boxes into a premultiplied BGRA buffer
//! (the format `UpdateLayeredWindow` wants). Pure code, so it is unit-tested
//! on every platform. Real per-pixel alpha is what lets the user see the
//! content *behind* a label.

use crate::color::Rgb;

/// Coverage (0..=1) of a rounded rectangle `[0,w]x[0,h]` at point `(px,py)`.
pub fn rounded_rect_coverage(px: f32, py: f32, w: f32, h: f32, radius: f32) -> f32 {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    let qx = (px - cx).abs() - (cx - r);
    let qy = (py - cy).abs() - (cy - r);
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
    (0.5 - d).clamp(0.0, 1.0) // 1px wide anti-aliasing ramp
}

/// Source-over of `rgb` with `alpha` onto a premultiplied BGRA pixel.
pub fn blend(dst: &mut [u8], rgb: Rgb, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    let mix = |d: u8, s: u8| (s as f32 * a + d as f32 * inv).round().min(255.0) as u8;
    dst[0] = mix(dst[0], rgb.b);
    dst[1] = mix(dst[1], rgb.g);
    dst[2] = mix(dst[2], rgb.r);
    dst[3] = (255.0 * a + dst[3] as f32 * inv).round().min(255.0) as u8;
}

/// A BGRA premultiplied canvas.
pub struct Canvas<'a> {
    pub data: &'a mut [u8],
    pub width: i32,
    pub height: i32,
}

/// A coverage mask: one byte per pixel, row-major, `w * h` long.
pub struct Mask<'a> {
    pub w: i32,
    pub h: i32,
    pub data: &'a [u8],
}

pub struct BoxStyle {
    pub bg: Rgb,
    pub bg_alpha: f32,
    pub border: Rgb,
    pub border_alpha: f32,
    pub border_px: f32,
    pub radius: f32,
}

impl Canvas<'_> {
    fn px(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let i = ((y * self.width + x) * 4) as usize;
        self.data.get_mut(i..i + 4)
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    /// Draws a rounded box (fill, then border ring on top) at `(x,y)`.
    pub fn draw_box(&mut self, x: i32, y: i32, w: i32, h: i32, s: &BoxStyle) {
        let (wf, hf) = (w as f32, h as f32);
        let inner_r = (s.radius - s.border_px).max(0.0);
        for dy in 0..h {
            for dx in 0..w {
                let (fx, fy) = (dx as f32 + 0.5, dy as f32 + 0.5);
                let outer = rounded_rect_coverage(fx, fy, wf, hf, s.radius);
                if outer <= 0.0 {
                    continue;
                }
                let Some(p) = self.px(x + dx, y + dy) else {
                    continue;
                };
                if s.border_px > 0.0 && s.border_alpha > 0.0 {
                    // Fill covers the whole shape; the ring replaces it where it applies.
                    let inner = rounded_rect_coverage(
                        fx - s.border_px,
                        fy - s.border_px,
                        wf - 2.0 * s.border_px,
                        hf - 2.0 * s.border_px,
                        inner_r,
                    );
                    blend(p, s.bg, s.bg_alpha * outer);
                    blend(p, s.border, s.border_alpha * outer * (1.0 - inner));
                } else {
                    blend(p, s.bg, s.bg_alpha * outer);
                }
            }
        }
    }

    /// Composites a coverage mask (one byte per pixel, row-major) tinted with `rgb`.
    pub fn draw_mask(&mut self, x: i32, y: i32, mask: &Mask<'_>, rgb: Rgb, a: f32) {
        for my in 0..mask.h {
            for mx in 0..mask.w {
                let cov = mask.data[(my * mask.w + mx) as usize];
                if cov == 0 {
                    continue;
                }
                if let Some(p) = self.px(x + mx, y + my) {
                    blend(p, rgb, a * cov as f32 / 255.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(bg_alpha: f32) -> BoxStyle {
        BoxStyle {
            bg: Rgb::new(255, 0, 0),
            bg_alpha,
            border: Rgb::new(0, 0, 255),
            border_alpha: 1.0,
            border_px: 1.0,
            radius: 4.0,
        }
    }

    fn canvas(buf: &mut Vec<u8>, w: i32, h: i32) -> Canvas<'_> {
        buf.resize((w * h * 4) as usize, 0);
        Canvas {
            data: buf,
            width: w,
            height: h,
        }
    }

    fn at(buf: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn corners_are_cut_and_center_is_filled() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 20, 20);
        c.draw_box(0, 0, 20, 20, &style(1.0));
        assert_eq!(at(&buf, 20, 0, 0)[3], 0, "rounded corner stays transparent");
        assert_eq!(at(&buf, 20, 10, 10), [0, 0, 255, 255], "BGRA red, opaque");
    }

    #[test]
    fn border_is_drawn_on_edge() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 20, 20);
        c.draw_box(0, 0, 20, 20, &style(1.0));
        assert_eq!(at(&buf, 20, 10, 0), [255, 0, 0, 255], "BGRA blue edge");
    }

    #[test]
    fn transparent_background_keeps_pixels_see_through() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 20, 20);
        c.draw_box(0, 0, 20, 20, &style(0.0));
        assert_eq!(at(&buf, 20, 10, 10), [0, 0, 0, 0], "fully transparent fill");
        assert_eq!(at(&buf, 20, 10, 0)[3], 255, "border still visible");
    }

    #[test]
    fn half_opacity_is_premultiplied() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 20, 20);
        let mut s = style(0.5);
        s.border_alpha = 0.0;
        c.draw_box(0, 0, 20, 20, &s);
        let p = at(&buf, 20, 10, 10);
        assert_eq!(p[3], 128);
        assert_eq!(p[2], 128, "red channel premultiplied by alpha");
    }

    #[test]
    fn text_alpha_is_independent_from_background() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 4, 1);
        let mask = [255u8, 128, 0, 255];
        c.draw_mask(
            0,
            0,
            &Mask {
                w: 4,
                h: 1,
                data: &mask,
            },
            Rgb::new(255, 255, 255),
            0.5,
        );
        assert_eq!(at(&buf, 4, 0, 0)[3], 128);
        assert_eq!(at(&buf, 4, 1, 0)[3], 64);
        assert_eq!(at(&buf, 4, 2, 0)[3], 0);
    }

    #[test]
    fn drawing_outside_canvas_is_safe() {
        let mut buf = Vec::new();
        let mut c = canvas(&mut buf, 5, 5);
        c.draw_box(-3, -3, 20, 20, &style(1.0));
        c.draw_box(4, 4, 20, 20, &style(1.0));
    }

    #[test]
    fn coverage_is_one_inside_and_zero_outside() {
        assert_eq!(rounded_rect_coverage(10.0, 10.0, 20.0, 20.0, 5.0), 1.0);
        assert_eq!(rounded_rect_coverage(-5.0, 10.0, 20.0, 20.0, 5.0), 0.0);
    }
}
