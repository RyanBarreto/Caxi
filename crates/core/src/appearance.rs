//! Visual style of the hint labels, plus the geometry shared by the real
//! overlay and the settings preview.

use serde::{Deserialize, Serialize};

use crate::color::Rgb;

pub const FONT_SIZE_RANGE: (u8, u8) = (8, 48);
pub const FONT_WEIGHT_RANGE: (u16, u16) = (100, 900);
pub const PADDING_RANGE: (u8, u8) = (0, 20);
pub const RADIUS_RANGE: (u8, u8) = (0, 24);

/// Appearance of one hint label. Opacities are percentages (0 = invisible,
/// 100 = opaque) and are independent of each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub bg_color: Rgb,
    pub bg_opacity: u8,
    pub text_color: Rgb,
    pub text_opacity: u8,
    pub border_enabled: bool,
    pub border_color: Rgb,
    pub border_opacity: u8,
    /// Font height in pixels at 96 dpi.
    pub font_size: u8,
    /// CSS-like weight, 100..=900 (400 normal, 700 bold).
    pub font_weight: u16,
    /// Inner margin between the text and the label edge, in pixels at 96 dpi.
    pub label_padding: u8,
    pub corner_radius: u8,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            bg_color: Rgb::new(0xFF, 0xD7, 0x00),
            bg_opacity: 100,
            text_color: Rgb::new(0, 0, 0),
            text_opacity: 100,
            border_enabled: true,
            border_color: Rgb::new(0x8F, 0x3C, 0x00),
            border_opacity: 100,
            font_size: 13,
            font_weight: 700,
            label_padding: 3,
            corner_radius: 6,
        }
    }
}

impl Appearance {
    /// Clamps every numeric field into its valid range. Returns true if
    /// anything changed.
    pub fn clamp(&mut self) -> bool {
        let before = self.clone();
        self.bg_opacity = self.bg_opacity.min(100);
        self.text_opacity = self.text_opacity.min(100);
        self.border_opacity = self.border_opacity.min(100);
        self.font_size = self.font_size.clamp(FONT_SIZE_RANGE.0, FONT_SIZE_RANGE.1);
        self.font_weight = self
            .font_weight
            .clamp(FONT_WEIGHT_RANGE.0, FONT_WEIGHT_RANGE.1);
        self.label_padding = self.label_padding.clamp(PADDING_RANGE.0, PADDING_RANGE.1);
        self.corner_radius = self.corner_radius.clamp(RADIUS_RANGE.0, RADIUS_RANGE.1);
        *self != before
    }

    /// Pixel metrics for a given DPI scale (1.0 = 96 dpi).
    pub fn metrics(&self, scale: f32) -> LabelMetrics {
        LabelMetrics {
            font_px: ((self.font_size as f32 * scale).round() as i32).max(6),
            padding: (self.label_padding as f32 * scale).round() as i32,
            radius: self.corner_radius as f32 * scale,
            border_px: if self.border_enabled {
                (scale.round() as i32).max(1) as f32
            } else {
                0.0
            },
        }
    }

    pub fn bg_alpha(&self) -> f32 {
        self.bg_opacity.min(100) as f32 / 100.0
    }
    pub fn text_alpha(&self) -> f32 {
        self.text_opacity.min(100) as f32 / 100.0
    }
    pub fn border_alpha(&self) -> f32 {
        if self.border_enabled {
            self.border_opacity.min(100) as f32 / 100.0
        } else {
            0.0
        }
    }
}

/// Resolved pixel values for one DPI scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelMetrics {
    pub font_px: i32,
    pub padding: i32,
    pub radius: f32,
    pub border_px: f32,
}

impl LabelMetrics {
    /// Outer size of a label whose text measures `text_w` x `text_h`.
    pub fn box_size(&self, text_w: i32, text_h: i32) -> (i32, i32) {
        let b = self.border_px.ceil() as i32;
        let pad_x = self.padding + b;
        let pad_y = (self.padding / 2).max(0) + b;
        (text_w + 2 * pad_x, text_h + 2 * pad_y)
    }
    /// Offset of the text inside the box.
    pub fn text_offset(&self) -> (i32, i32) {
        let b = self.border_px.ceil() as i32;
        (self.padding + b, (self.padding / 2).max(0) + b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_original_look() {
        let a = Appearance::default();
        assert_eq!(a.bg_color.to_hex(), "#FFD700");
        assert_eq!(a.border_color.to_hex(), "#8F3C00");
        assert_eq!((a.bg_opacity, a.text_opacity), (100, 100));
        assert!(a.border_enabled);
    }

    #[test]
    fn clamp_repairs_out_of_range() {
        let mut a = Appearance {
            bg_opacity: 250,
            font_size: 1,
            font_weight: 5000,
            label_padding: 99,
            corner_radius: 200,
            ..Default::default()
        };
        assert!(a.clamp());
        assert_eq!(a.bg_opacity, 100);
        assert_eq!(a.font_size, FONT_SIZE_RANGE.0);
        assert_eq!(a.font_weight, 900);
        assert_eq!(a.label_padding, PADDING_RANGE.1);
        assert_eq!(a.corner_radius, RADIUS_RANGE.1);
        assert!(!a.clamp(), "second clamp is a no-op");
    }

    #[test]
    fn opacities_are_independent() {
        let a = Appearance {
            bg_opacity: 0,
            text_opacity: 100,
            ..Default::default()
        };
        assert_eq!(a.bg_alpha(), 0.0);
        assert_eq!(a.text_alpha(), 1.0);
    }

    #[test]
    fn disabled_border_has_no_width_or_alpha() {
        let a = Appearance {
            border_enabled: false,
            ..Default::default()
        };
        assert_eq!(a.border_alpha(), 0.0);
        assert_eq!(a.metrics(2.0).border_px, 0.0);
    }

    #[test]
    fn metrics_scale_with_dpi() {
        let a = Appearance::default();
        assert_eq!(a.metrics(1.0).font_px, 13);
        assert_eq!(a.metrics(2.0).font_px, 26);
        let (w, h) = a.metrics(1.0).box_size(20, 16);
        assert!(w > 20 && h > 16);
    }
}
