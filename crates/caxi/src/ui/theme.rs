//! The single place that defines the settings window's colours and styles.
//!
//! Light keeps egui's standard light look (plus the Caxi green); dark is a
//! neutral, low-glare palette. Pages never hard-code colours: they ask for
//! [`ok`], [`warn`], [`err`] or read the egui visuals, so both themes stay
//! legible. The colours of the hint labels are *not* handled here.

use caxi_core::ThemeMode;
use eframe::egui::{
    self, Color32, CornerRadius, Stroke, SystemTheme, Theme, ThemePreference, Ui, ViewportCommand,
    Visuals,
};

use crate::branding;

/// Dark palette.
pub struct Dark;

impl Dark {
    pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const SIDEBAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
    pub const PANEL: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
    pub const INPUT: Color32 = Color32::from_rgb(0x29, 0x29, 0x29);
    pub const BORDER: Color32 = Color32::from_rgb(0x35, 0x35, 0x35);
    pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
    pub const TEXT_WEAK: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
    pub const HOVER: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    pub const ACTIVE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
    pub const LINK: Color32 = Color32::from_rgb(0x6F, 0xBF, 0x69);
    pub const OK: Color32 = Color32::from_rgb(0x4C, 0xC2, 0x65);
    pub const WARN: Color32 = Color32::from_rgb(0xF0, 0xA0, 0x30);
    pub const ERR: Color32 = Color32::from_rgb(0xF2, 0x6B, 0x6B);
}

const LIGHT_OK: Color32 = Color32::from_rgb(0x2E, 0x8B, 0x3E);
const LIGHT_WARN: Color32 = Color32::from_rgb(0xD9, 0x77, 0x06);
const LIGHT_ERR: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);

fn green() -> Color32 {
    Color32::from_rgb(branding::GREEN[0], branding::GREEN[1], branding::GREEN[2])
}

/// Colour of "success / active" text in the current theme.
pub fn ok(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Dark::OK
    } else {
        LIGHT_OK
    }
}
/// Colour of warnings in the current theme.
pub fn warn(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Dark::WARN
    } else {
        LIGHT_WARN
    }
}
/// Colour of errors in the current theme.
pub fn err(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Dark::ERR
    } else {
        LIGHT_ERR
    }
}

/// Background of the navigation sidebar (`None` = the default panel colour).
pub fn sidebar_fill(ui: &Ui) -> Option<Color32> {
    ui.visuals().dark_mode.then_some(Dark::SIDEBAR)
}

fn dark_visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = Dark::BG;
    v.window_fill = Dark::PANEL;
    v.window_stroke = Stroke::new(1.0, Dark::BORDER);
    v.extreme_bg_color = Dark::INPUT; // text fields, sliders' rails, scroll areas
    v.text_edit_bg_color = Some(Dark::INPUT);
    v.faint_bg_color = Dark::PANEL;
    v.code.bg_color = Dark::INPUT;
    v.hyperlink_color = Dark::LINK;
    v.warn_fg_color = Dark::WARN;
    v.error_fg_color = Dark::ERR;
    v.weak_text_color = Some(Dark::TEXT_WEAK);
    v.selection.bg_fill = green();
    v.selection.stroke = Stroke::new(1.0, Dark::TEXT);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = Dark::PANEL;
    w.noninteractive.weak_bg_fill = Dark::PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, Dark::BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, Dark::TEXT);
    w.inactive.bg_fill = Dark::INPUT;
    w.inactive.weak_bg_fill = Dark::INPUT;
    w.inactive.bg_stroke = Stroke::new(1.0, Dark::BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, Dark::TEXT);
    w.hovered.bg_fill = Dark::HOVER;
    w.hovered.weak_bg_fill = Dark::HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, Dark::TEXT_WEAK);
    w.hovered.fg_stroke = Stroke::new(1.5, Dark::TEXT);
    w.active.bg_fill = Dark::ACTIVE;
    w.active.weak_bg_fill = Dark::ACTIVE;
    w.active.bg_stroke = Stroke::new(1.0, green());
    w.active.fg_stroke = Stroke::new(2.0, Dark::TEXT);
    w.open.bg_fill = Dark::HOVER;
    w.open.weak_bg_fill = Dark::HOVER;
    w.open.bg_stroke = Stroke::new(1.0, Dark::BORDER);
    w.open.fg_stroke = Stroke::new(1.0, Dark::TEXT);
    v
}

fn light_visuals() -> Visuals {
    // Unchanged from before the dark theme existed.
    let mut v = Visuals::light();
    v.selection.bg_fill = green();
    v.hyperlink_color = green();
    v
}

/// Spacing and rounding shared by both themes.
fn shape(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    style.spacing.slider_width = 190.0;
    let r = CornerRadius::same(7);
    let w = &mut style.visuals.widgets;
    w.noninteractive.corner_radius = r;
    w.inactive.corner_radius = r;
    w.hovered.corner_radius = r;
    w.active.corner_radius = r;
}

/// Installs both palettes and selects the one `mode` asks for. Safe to call at
/// any time: the window repaints in the new theme immediately.
pub fn apply(ctx: &egui::Context, mode: ThemeMode) {
    ctx.set_visuals_of(Theme::Dark, dark_visuals());
    ctx.set_visuals_of(Theme::Light, light_visuals());
    ctx.all_styles_mut(shape);
    ctx.set_theme(match mode {
        ThemeMode::System => ThemePreference::System,
        ThemeMode::Light => ThemePreference::Light,
        ThemeMode::Dark => ThemePreference::Dark,
    });
    // The native title bar follows the same choice where Windows allows it.
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(match mode {
        ThemeMode::System => SystemTheme::SystemDefault,
        ThemeMode::Light => SystemTheme::Light,
        ThemeMode::Dark => SystemTheme::Dark,
    }));
}
