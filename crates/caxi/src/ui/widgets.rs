//! Reusable controls: colour picker with HEX, opacity sliders, shortcut
//! capture and the "inherit / customise" row used by profiles.

use caxi_core::i18n::{tr, tr_args};
use caxi_core::{Hotkey, Key, Message, Rgb};
use caxi_windows::Command;
use eframe::egui::{self, RichText, Ui};

pub use super::theme::{err, ok, warn};

use crate::{capture, text};

const LABEL_WIDTH: f32 = 270.0;

/// State shared by the shortcut controls: which one is listening for keys, and
/// commands to forward to the engine (pause / resume the global hotkeys).
#[derive(Default)]
pub struct Sx {
    pub capture: Option<String>,
    modifier_tap: capture::ModifierTap,
    pub cmds: Vec<Command>,
}

impl Sx {
    fn start(&mut self, id: &str, suspend_hotkeys: bool) {
        self.stop();
        self.modifier_tap = Default::default();
        self.capture = Some(id.to_string());
        if suspend_hotkeys {
            self.cmds.push(Command::SuspendHotkeys);
        }
    }

    pub fn stop(&mut self) {
        if self.capture.take().is_some() {
            // Harmless when nothing was suspended: resuming re-syncs the registrations.
            self.cmds.push(Command::ResumeHotkeys);
        }
    }
}

/// A setting either edited directly (global profile) or as an optional
/// override of an inherited value (app / site profile).
pub enum Target<'a, T> {
    Direct(&'a mut T),
    Override {
        value: &'a mut Option<T>,
        inherited: &'a T,
    },
}

/// One labelled row. For overrides it shows a "Personalizar" checkbox; while
/// unchecked the inherited value is shown dimmed.
pub fn row<T: Clone>(
    ui: &mut Ui,
    label: &str,
    target: Target<'_, T>,
    show: impl Fn(&T) -> String,
    edit: impl FnOnce(&mut Ui, &mut T),
) {
    // Narrower in the profile editor, so the value still fits beside it.
    let width = (ui.available_width() * 0.4).clamp(150.0, LABEL_WIDTH);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(width, 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(width, 22.0));
                ui.set_max_width(width);
                // Wraps instead of truncating: translations differ in length.
                ui.add(egui::Label::new(label).wrap());
            },
        );
        match target {
            Target::Direct(v) => edit(ui, v),
            Target::Override { value, inherited } => {
                let mut custom = value.is_some();
                if ui
                    .checkbox(&mut custom, tr("widgets.customize"))
                    .on_hover_text(tr("widgets.customize_tooltip"))
                    .changed()
                {
                    *value = custom.then(|| inherited.clone());
                }
                match value {
                    Some(v) => edit(ui, v),
                    None => {
                        let text = tr_args("widgets.inherited", &[("value", &show(inherited))]);
                        ui.add(egui::Label::new(RichText::new(text).weak()).wrap());
                    }
                }
            }
        }
    });
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

pub fn section(ui: &mut Ui, title: &str) -> egui::Response {
    ui.add_space(10.0);
    let response = ui.label(RichText::new(title).strong().size(15.0));
    ui.add_space(2.0);
    response
}

/// Colour button (visual picker) plus a HEX box that accepts `#RRGGBB` / `#RGB`.
pub fn color_field(ui: &mut Ui, c: &mut Rgb) {
    let mut arr = [c.r, c.g, c.b];
    if egui::color_picker::color_edit_button_srgb(ui, &mut arr).changed() {
        *c = Rgb::new(arr[0], arr[1], arr[2]);
    }
    let id = ui.scope_id().with("hex-buffer");
    let mut buf: String = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| c.to_hex());
    let valid = buf.parse::<Rgb>().is_ok();
    let resp = ui.add(
        egui::TextEdit::singleline(&mut buf)
            .desired_width(74.0)
            .char_limit(7)
            .font(egui::TextStyle::Monospace)
            .text_color(if valid {
                ui.visuals().text_color()
            } else {
                err(ui)
            }),
    );
    if resp.has_focus() {
        if let Ok(parsed) = buf.parse::<Rgb>() {
            *c = parsed;
        }
        ui.data_mut(|d| d.insert_temp(id, buf));
    } else {
        ui.data_mut(|d| d.remove::<String>(id)); // follows the picker again
    }
}

pub fn percent_slider(ui: &mut Ui, v: &mut u8) {
    let mut x = (*v).min(100);
    ui.add(egui::Slider::new(&mut x, 0..=100).suffix("%"));
    *v = x;
}

pub fn bool_switch(ui: &mut Ui, v: &mut bool, text: &str) {
    ui.checkbox(v, text);
}

/// Shortcut editor: shows the combination, "Alterar…" listens for a new one,
/// and a text box allows typing it (needed for the Windows key).
pub fn hotkey_field(ui: &mut Ui, sx: &mut Sx, id: &str, hk: &mut Hotkey) {
    let listening = sx.capture.as_deref() == Some(id);
    let err_id = ui.scope_id().with(("hk-err", id));
    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(hk.to_string()).monospace().size(15.0));
            if listening {
                ui.label(RichText::new(tr("widgets.press_combination")).color(warn(ui)));
                let events = ui.ctx().input(|i| i.events.clone());
                // A combination wins over a modifier released in the same frame.
                let tapped = sx.modifier_tap.feed(&events);
                if let Some(result) = capture::from_events(&events).or(tapped) {
                    sx.stop();
                    if let capture::Captured::Hotkey(h) = result {
                        match h.validate() {
                            Ok(()) => {
                                *hk = h;
                                ui.data_mut(|d| d.remove::<Message>(err_id));
                            }
                            Err(e) => {
                                ui.data_mut(|d| d.insert_temp(err_id, text::hotkey_error(&e)));
                            }
                        }
                    }
                }
            } else {
                let r = ui.button(tr("widgets.change"));
                if r.clicked() {
                    r.surrender_focus(); // otherwise Space/Enter would click it again
                    sx.start(id, true);
                }
            }
            let typed_id = ui.scope_id().with(("hk-typed", id));
            let mut buf: String = ui.data_mut(|d| d.get_temp(typed_id)).unwrap_or_default();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut buf)
                    .desired_width(120.0)
                    .hint_text(tr("widgets.type_hint")),
            );
            if resp.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && !buf.trim().is_empty()
            {
                match buf.parse::<Hotkey>().and_then(|h| h.validate().map(|()| h)) {
                    Ok(h) => {
                        *hk = h;
                        buf.clear();
                        ui.data_mut(|d| d.remove::<Message>(err_id));
                    }
                    Err(e) => {
                        ui.data_mut(|d| d.insert_temp(err_id, text::hotkey_error(&e)));
                    }
                }
            }
            ui.data_mut(|d| d.insert_temp(typed_id, buf));
        });
        if let Some(e) = ui.data_mut(|d| d.get_temp::<Message>(err_id)) {
            ui.label(RichText::new(e.text()).small().color(err(ui)));
        }
        if hk.needs_typing_protection() {
            hint(ui, tr("hotkey.single_info"));
        }
    });
}

/// Single-key editor for scroll bindings.
pub fn key_field(ui: &mut Ui, sx: &mut Sx, id: &str, k: &mut Key) {
    let listening = sx.capture.as_deref() == Some(id);
    ui.horizontal(|ui| {
        if listening {
            ui.label(RichText::new(tr("widgets.press_key")).color(warn(ui)));
            let events = ui.ctx().input(|i| i.events.clone());
            if let Some(new) = capture::single_key(&events) {
                *k = new;
                sx.stop();
            }
            if ui.small_button(tr("common.cancel")).clicked() {
                sx.stop();
            }
        } else {
            let r = ui.button(RichText::new(k.to_string()).monospace());
            if r.on_hover_text(tr("widgets.key_tooltip")).clicked() {
                sx.start(id, false);
            }
        }
    });
}

/// A clickable list entry: a title and a detail line, left aligned, each cut
/// with "…" when too long. Focusable, so Tab and Enter work.
pub fn entry(ui: &mut Ui, selected: bool, title: &str, detail: &str, dim: bool) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 38.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            true,
            selected,
            format!("{title}, {detail}"),
        )
    });
    let visuals = ui.style().interact_selectable(&response, selected);
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    let strong = if dim {
        ui.visuals().weak_text_color()
    } else {
        visuals.text_color()
    };
    let weak = if selected {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    for (text, font, color, y) in [(title, 14.0, strong, 3.0), (detail, 11.5, weak, 21.0)] {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            egui::FontId::proportional(font),
            color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 12.0);
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(rect.min + egui::vec2(6.0, y), galley, color);
    }
    response
}
