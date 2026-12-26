//! Reusable controls: colour picker with HEX, opacity sliders, shortcut
//! capture and the "inherit / customise" row used by profiles.

use std::time::{Duration, Instant};

use caxi_core::i18n::{tr, tr_args};
use caxi_core::{Hotkey, Key, Message, Rgb};
use caxi_windows::capture::Captured;
use caxi_windows::Command;
use eframe::egui::{self, RichText, Ui};

pub use super::theme::{err, ok, warn};

use crate::text;

/// A capture left open this long is abandoned, giving the keyboard back.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(30);

const LABEL_WIDTH: f32 = 270.0;

/// State shared by the shortcut controls: which one is listening for keys, and
/// commands to forward to the engine (pause / resume the global hotkeys).
#[derive(Default)]
pub struct Sx {
    pub capture: Option<String>,
    started: Option<Instant>,
    /// What the engine captured and the user has not confirmed yet.
    pending: Option<Captured>,
    /// Use the pressed side of a modifier instead of either side.
    one_side: bool,
    /// The same shortcut was pressed twice: confirms without the mouse.
    repeated: bool,
    unavailable: bool,
    pub cmds: Vec<Command>,
}

impl Sx {
    fn start(&mut self, id: &str) {
        self.stop();
        self.unavailable = false;
        self.capture = Some(id.to_string());
        self.started = Some(Instant::now());
        self.cmds.push(Command::SuspendHotkeys);
    }

    pub fn stop(&mut self) {
        self.clear();
        self.started = None;
        if self.capture.take().is_some() {
            // Removes the capture hook and re-syncs the registrations.
            self.cmds.push(Command::ResumeHotkeys);
        }
    }

    fn clear(&mut self) {
        self.pending = None;
        self.one_side = false;
        self.repeated = false;
    }

    /// The engine captured a shortcut.
    pub fn receive(&mut self, captured: Captured) {
        if self.capture.is_none() {
            return;
        }
        if self.pending == Some(captured) {
            self.repeated = true;
        } else {
            self.clear();
            self.pending = Some(captured);
        }
    }

    pub fn capture_unavailable(&mut self) {
        self.stop();
        self.unavailable = true;
    }

    fn chosen(&self) -> Option<Hotkey> {
        let c = self.pending?;
        Some(c.sided.filter(|_| self.one_side).unwrap_or(c.hotkey))
    }

    fn expire(&mut self, ctx: &egui::Context) {
        if self.started.is_some_and(|t| t.elapsed() >= CAPTURE_TIMEOUT) {
            self.stop();
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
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
    let err_id = ui.scope_id().with(("hk-err", id));
    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text::hotkey(hk)).monospace().size(15.0));
            if sx.capture.as_deref() != Some(id) {
                let r = ui.button(tr("widgets.change"));
                if r.clicked() {
                    r.surrender_focus(); // otherwise Space/Enter would click it again
                    ui.data_mut(|d| d.remove::<Message>(err_id));
                    sx.start(id);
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
                let parsed = text::parse_typed(&buf, caxi_windows::layout::hotkey_for_char)
                    .and_then(|h| h.validate().map(|()| h));
                match parsed {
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
        if sx.capture.as_deref() == Some(id) {
            capture_panel(ui, sx, hk);
        }
        if let Some(e) = ui.data_mut(|d| d.get_temp::<Message>(err_id)) {
            ui.label(RichText::new(e.text()).small().color(err(ui)));
        }
        if sx.unavailable {
            hint(ui, tr("widgets.capture_unavailable"));
        }
        if hk.needs_typing_protection() {
            hint(ui, tr("hotkey.single_info"));
        }
        if let Some(caution) = hk.caution() {
            ui.label(RichText::new(tr(caution)).small().color(warn(ui)));
        }
    });
}

/// What has been pressed so far, with Confirm, Clear and Cancel.
fn capture_panel(ui: &mut Ui, sx: &mut Sx, hk: &mut Hotkey) {
    let chosen = sx.chosen();
    let problem = chosen.and_then(|h| h.validate().err());
    let mut confirm = sx.repeated;
    ui.horizontal_wrapped(|ui| {
        match chosen {
            Some(h) => ui.label(RichText::new(text::hotkey(&h)).monospace().size(15.0)),
            None => ui.label(RichText::new(tr("widgets.press_combination")).color(warn(ui))),
        };
        if sx.pending.is_some_and(|c| c.sided.is_some()) {
            let label = if sx.one_side {
                tr("widgets.either_side")
            } else {
                tr("widgets.only_this_side")
            };
            if ui.small_button(label).clicked() {
                sx.one_side = !sx.one_side;
                sx.repeated = false;
            }
        }
    });
    let valid = chosen.filter(|_| problem.is_none());
    ui.horizontal(|ui| {
        confirm |= ui
            .add_enabled(valid.is_some(), egui::Button::new(tr("widgets.confirm")))
            .clicked();
        if ui.button(tr("widgets.clear")).clicked() {
            sx.clear();
        }
        if ui.button(tr("common.cancel")).clicked() {
            sx.stop();
        }
    });
    if let Some(e) = &problem {
        ui.label(
            RichText::new(text::hotkey_error(e).text())
                .small()
                .color(err(ui)),
        );
    }
    hint(ui, tr("widgets.confirm_hint"));
    if let (true, Some(h)) = (confirm, valid) {
        *hk = h;
        sx.stop();
    }
    sx.expire(ui.ctx());
}

/// Single-key editor for scroll bindings.
pub fn key_field(ui: &mut Ui, sx: &mut Sx, id: &str, k: &mut Key) {
    let listening = sx.capture.as_deref() == Some(id);
    ui.horizontal(|ui| {
        if listening {
            ui.label(RichText::new(tr("widgets.press_key")).color(warn(ui)));
            // Esc is a valid binding here, so cancelling is done with the button.
            let plain = sx
                .chosen()
                .filter(|h| !h.ctrl && !h.alt && !h.win && !h.altgr && !h.key.is_modifier());
            if let Some(h) = plain {
                *k = h.key;
                sx.stop();
            }
            if ui.small_button(tr("common.cancel")).clicked() {
                sx.stop();
            }
            sx.expire(ui.ctx());
        } else {
            let shown = text::hotkey(&Hotkey::single(*k));
            let r = ui.button(RichText::new(shown).monospace());
            if r.on_hover_text(tr("widgets.key_tooltip")).clicked() {
                sx.start(id);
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
