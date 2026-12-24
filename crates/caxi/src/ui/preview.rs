//! Live preview of the hint labels. Colours and opacities are exact (same
//! maths as the real overlay); the typeface is egui's, so glyph shapes differ
//! slightly. "Testar na tela" shows the genuine overlay.

use caxi_core::i18n::tr;
use caxi_core::Appearance;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};

fn rgba(c: caxi_core::Rgb, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A fake window with text and colourful bands, so see-through backgrounds are obvious.
pub fn show(ui: &mut Ui, a: &Appearance) {
    let width = ui.available_width().clamp(280.0, 640.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 190.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 8.0, Color32::from_rgb(0xF4, 0xF5, 0xF7));
    // Title bar + content, like a real window.
    let bar = Rect::from_min_size(rect.min, egui::vec2(rect.width(), 26.0));
    p.rect_filled(bar, 8.0, Color32::from_rgb(0x3B, 0x42, 0x4D));
    p.text(
        bar.left_center() + egui::vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        tr("preview.window"),
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    let bands = [
        Color32::from_rgb(0x4F, 0x9D, 0x69),
        Color32::from_rgb(0xE9, 0xB4, 0x4C),
        Color32::from_rgb(0xC1, 0x4D, 0x4D),
        Color32::from_rgb(0x4D, 0x7C, 0xC1),
    ];
    let item_w = (rect.width() - 24.0) / 4.0;
    let mut anchors: Vec<Pos2> = Vec::new();
    for (i, c) in bands.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + 12.0 + i as f32 * item_w, rect.top() + 40.0),
            egui::vec2(item_w - 10.0, 46.0),
        );
        p.rect_filled(r, 6.0, *c);
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            tr([
                "preview.open",
                "preview.save",
                "preview.delete",
                "preview.send",
            ][i]),
            FontId::proportional(16.0),
            Color32::WHITE,
        );
        anchors.push(r.left_top() + egui::vec2(4.0, 4.0));
    }
    for line in 0..3 {
        let y = rect.top() + 104.0 + line as f32 * 26.0;
        p.text(
            Pos2::new(rect.left() + 14.0, y),
            Align2::LEFT_TOP,
            tr("preview.text"),
            FontId::proportional(14.0),
            Color32::from_rgb(0x22, 0x26, 0x2B),
        );
        if line < 2 {
            anchors.push(Pos2::new(rect.left() + 40.0 + line as f32 * 160.0, y - 2.0));
        }
    }

    let m = a.metrics(1.0);
    let labels = ["A", "S", "D", "FG", "HJ", "KL"];
    for (pos, text) in anchors.iter().zip(labels) {
        let font = FontId::proportional(m.font_px as f32);
        let galley = p.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
        let (w, h) = m.box_size(galley.size().x.ceil() as i32, galley.size().y.ceil() as i32);
        let r = Rect::from_min_size(*pos, egui::vec2(w as f32, h as f32));
        let round = m.radius.min(r.height() / 2.0);
        p.rect_filled(r, round, rgba(a.bg_color, a.bg_alpha()));
        if a.border_enabled && a.border_alpha() > 0.0 {
            p.rect_stroke(
                r,
                round,
                Stroke::new(m.border_px, rgba(a.border_color, a.border_alpha())),
                StrokeKind::Inside,
            );
        }
        let (ox, oy) = m.text_offset();
        let at = r.min + egui::vec2(ox as f32, oy as f32);
        let color = rgba(a.text_color, a.text_alpha());
        // egui has one weight per font: emulate heavier weights with a faint double strike.
        if a.font_weight >= 600 {
            p.text(
                at + egui::vec2(0.6, 0.0),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                color,
            );
        }
        p.text(at, Align2::LEFT_TOP, text, font, color);
    }
}
