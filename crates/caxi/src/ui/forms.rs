//! Forms used twice: for the global profile (edit values directly) and for
//! app/site profiles (each option can inherit or override).

use caxi_core::i18n::{tr, tr_args};
use caxi_core::scroll::SPEED_NAME_KEYS;
use caxi_core::settings::RightClickOverlap;
use caxi_core::{
    Appearance, Hotkey, Message, Overrides, ScrollDelivery, Settings, TypingProtection,
};
use eframe::egui::{self, RichText, Ui};

use super::preview;
use super::widgets::*;
use crate::text;

pub enum Form<'a> {
    Direct(&'a mut Settings),
    Ov {
        o: &'a mut Overrides,
        base: &'a Settings,
    },
}

impl Form<'_> {
    /// Settings that apply with the current edits.
    pub fn effective(&self) -> Settings {
        match self {
            Form::Direct(s) => (**s).clone(),
            Form::Ov { o, base } => {
                let mut s = (*base).clone();
                o.apply_to(&mut s);
                s
            }
        }
    }

    fn is_override(&self) -> bool {
        matches!(self, Form::Ov { .. })
    }
}

/// `t!(form, appearance.bg_color)` -> the matching [`Target`] for that field.
macro_rules! t {
    ($form:expr, $($p:ident).+) => {
        match &mut *$form {
            Form::Direct(s) => Target::Direct(&mut s.$($p).+),
            Form::Ov { o, base } => Target::Override {
                value: &mut o.$($p).+,
                inherited: &base.$($p).+,
            },
        }
    };
}

pub fn appearance_form(ui: &mut Ui, form: &mut Form, preview_request: &mut Option<Appearance>) {
    let eff = form.effective().appearance;
    preview::show(ui, &eff);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .button(tr("appearance.test"))
            .on_hover_text(tr("appearance.test_tooltip"))
            .clicked()
        {
            *preview_request = Some(eff.clone());
        }
        let reset = if form.is_override() {
            tr("appearance.inherit_all")
        } else {
            tr("appearance.reset")
        };
        if ui.button(reset).clicked() {
            match form {
                Form::Direct(s) => s.appearance = Appearance::default(),
                Form::Ov { o, .. } => o.appearance = Default::default(),
            }
        }
    });

    section(ui, tr("appearance.colors"));
    row(
        ui,
        tr("appearance.bg_color"),
        t!(form, appearance.bg_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        tr("appearance.bg_opacity"),
        t!(form, appearance.bg_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );
    row(
        ui,
        tr("appearance.text_color"),
        t!(form, appearance.text_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        tr("appearance.text_opacity"),
        t!(form, appearance.text_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );
    hint(ui, tr("appearance.opacity_hint"));

    section(ui, tr("appearance.border"));
    row(
        ui,
        tr("appearance.border_show"),
        t!(form, appearance.border_enabled),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.enabled")),
    );
    row(
        ui,
        tr("appearance.border_color"),
        t!(form, appearance.border_color),
        |c| c.to_hex(),
        color_field,
    );
    row(
        ui,
        tr("appearance.border_opacity"),
        t!(form, appearance.border_opacity),
        |v| format!("{v}%"),
        percent_slider,
    );

    section(ui, tr("appearance.size_shape"));
    row(
        ui,
        tr("appearance.font_size"),
        t!(form, appearance.font_size),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 8..=48).suffix(" px"));
        },
    );
    row(
        ui,
        tr("appearance.font_weight"),
        t!(form, appearance.font_weight),
        |v| weight_name(*v),
        |ui, v| {
            let mut w = *v as u32;
            ui.add(egui::Slider::new(&mut w, 100..=900).step_by(100.0));
            *v = w as u16;
            ui.label(weight_name(*v));
        },
    );
    row(
        ui,
        tr("appearance.padding"),
        t!(form, appearance.label_padding),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0..=20).suffix(" px"));
        },
    );
    row(
        ui,
        tr("appearance.radius"),
        t!(form, appearance.corner_radius),
        |v| format!("{v} px"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0..=24).suffix(" px"));
        },
    );
}

pub fn alphabet_form(ui: &mut Ui, form: &mut Form) {
    row(
        ui,
        tr("letters.label"),
        t!(form, alphabet),
        |v| v.clone(),
        |ui, v| {
            ui.add(
                egui::TextEdit::singleline(v)
                    .desired_width(190.0)
                    .font(egui::TextStyle::Monospace),
            );
        },
    );
    let settings = form.effective();
    match caxi_core::validate_alphabet(&settings.alphabet) {
        Ok(clean) => {
            let (clean, _) = settings.right_click_key.plan(&clean);
            let sample = caxi_core::generate_labels(&clean, 12)
                .join("  ")
                .to_uppercase();
            hint(ui, &tr_args("letters.first", &[("sample", &sample)]));
        }
        Err(e) => {
            ui.label(
                RichText::new(text::alphabet_error(&e).text())
                    .small()
                    .color(err(ui)),
            );
        }
    }
    hint(ui, tr("letters.tip"));
}

pub fn shortcuts_form(ui: &mut Ui, sx: &mut Sx, form: &mut Form, show_global_keys: bool) {
    section(ui, tr("shortcuts.global"));
    if show_global_keys {
        row(
            ui,
            tr("shortcuts.show_labels"),
            t!(form, hint_hotkey),
            text::hotkey,
            |ui, v| hotkey_field(ui, sx, "hint", v),
        );
        row(
            ui,
            tr("shortcuts.taskbar_labels"),
            t!(form, taskbar_hotkey),
            text::hotkey,
            |ui, v| hotkey_field(ui, sx, "taskbar", v),
        );
        row(
            ui,
            tr("shortcuts.toggle_scroll"),
            t!(form, scroll_toggle_hotkey),
            text::hotkey,
            |ui, v| hotkey_field(ui, sx, "scroll", v),
        );
    } else {
        hint(ui, tr("shortcuts.site_inherits"));
    }
    if show_global_keys {
        let e = form.effective();
        if [e.hint_hotkey, e.taskbar_hotkey, e.scroll_toggle_hotkey]
            .iter()
            .any(|h| h.may_conflict_with_altgr())
        {
            ui.label(
                RichText::new(tr("hotkey.altgr_warning"))
                    .small()
                    .color(warn(ui)),
            );
        }
    }
    right_click_row(ui, sx, form);
    protection_row(ui, form);
    section(ui, tr("shortcuts.scroll_keys"));
    row(
        ui,
        tr("shortcuts.scroll_keys_row"),
        t!(form, scroll.keys),
        |k| format!("{} {} {} {}", k.down, k.up, k.left, k.right),
        |ui, k| {
            egui::Grid::new(ui.scope_id().with("scroll-keys"))
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(tr("shortcuts.down"));
                    key_field(ui, sx, "k-down", &mut k.down);
                    ui.end_row();
                    ui.label(tr("shortcuts.up"));
                    key_field(ui, sx, "k-up", &mut k.up);
                    ui.end_row();
                    ui.label(tr("shortcuts.left"));
                    key_field(ui, sx, "k-left", &mut k.left);
                    ui.end_row();
                    ui.label(tr("shortcuts.right"));
                    key_field(ui, sx, "k-right", &mut k.right);
                    ui.end_row();
                    for (i, key) in SPEED_NAME_KEYS.iter().enumerate() {
                        ui.label(tr_args("shortcuts.speed", &[("speed", tr(key))]));
                        key_field(ui, sx, &format!("k-speed{i}"), &mut k.speeds[i]);
                        ui.end_row();
                    }
                    ui.label(tr("shortcuts.next_area"));
                    key_field(ui, sx, "k-area", &mut k.next_area);
                    ui.end_row();
                    ui.label(tr("shortcuts.exit"));
                    key_field(ui, sx, "k-exit", &mut k.exit);
                    ui.end_row();
                });
        },
    );
    hint(ui, tr("shortcuts.scroll_keys_hint"));
}

fn right_click_row(ui: &mut Ui, sx: &mut Sx, form: &mut Form) {
    ui.add_space(6.0);
    row(
        ui,
        tr("shortcuts.right_click"),
        t!(form, right_click_key),
        |k| match k.key() {
            Some(key) => text::hotkey(&Hotkey::single(key)),
            None => tr("right_click.off").to_string(),
        },
        |ui, v| right_click_field(ui, sx, v),
    );
    hint(ui, tr("shortcuts.right_click_hint"));

    let eff = form.effective();
    let Some(key) = eff.right_click_key.key() else {
        return;
    };
    let name = text::hotkey(&Hotkey::single(key));
    if let Some(letter) = eff.right_click_key.label_char() {
        if eff.alphabet.to_ascii_lowercase().contains(letter) {
            let m = Message::new("right_click.letter_removed").arg("key", &name);
            hint(ui, &m.text());
        }
    }
    for overlap in eff.right_click_overlaps() {
        let (message, function) = match overlap {
            RightClickOverlap::SameKey(f) => ("right_click.warn_same", f),
            RightClickOverlap::PartOfShortcut(f) => ("right_click.warn_chord", f),
        };
        let m = Message::new(message)
            .arg("key", &name)
            .msg("a", Message::new(function));
        ui.label(RichText::new(m.text()).small().color(warn(ui)));
    }
}

fn protection_row(ui: &mut Ui, form: &mut Form) {
    section(ui, tr("protection.title"));
    row(
        ui,
        tr("protection.title"),
        t!(form, typing_protection),
        |v| tr(v.label_key()).to_string(),
        |ui, v| {
            egui::ComboBox::from_id_salt(ui.scope_id().with("typing-protection"))
                .selected_text(tr(v.label_key()))
                .show_ui(ui, |ui| {
                    for mode in TypingProtection::ALL {
                        ui.selectable_value(v, mode, tr(mode.label_key()));
                    }
                });
        },
    );
    match form.effective().typing_protection {
        TypingProtection::Smart => hint(ui, tr("protection.smart_hint")),
        TypingProtection::Always => {
            ui.label(
                RichText::new(tr("protection.always_warning"))
                    .small()
                    .color(warn(ui)),
            );
        }
        TypingProtection::Off => hint(ui, tr("protection.off_hint")),
    }
}

pub fn scroll_form(ui: &mut Ui, form: &mut Form) {
    section(ui, tr("scroll.speeds"));
    row(
        ui,
        tr("scroll.multipliers"),
        t!(form, scroll.speeds),
        |s| format!("{}× {}× {}× {}×", s[0], s[1], s[2], s[3]),
        |ui, s| {
            for (i, v) in s.iter_mut().enumerate() {
                ui.add(
                    egui::DragValue::new(v)
                        .speed(0.05)
                        .range(0.1..=20.0)
                        .suffix("×"),
                )
                .on_hover_text(tr(SPEED_NAME_KEYS[i]));
            }
        },
    );
    row(
        ui,
        tr("scroll.start_speed"),
        t!(form, scroll.default_speed),
        |v| tr(SPEED_NAME_KEYS[(*v as usize).min(3)]).to_string(),
        |ui, v| {
            egui::ComboBox::from_id_salt(ui.scope_id().with("default-speed"))
                .selected_text(tr(SPEED_NAME_KEYS[(*v as usize).min(3)]))
                .show_ui(ui, |ui| {
                    for (i, key) in SPEED_NAME_KEYS.iter().enumerate() {
                        ui.selectable_value(v, i as u8, tr(key));
                    }
                });
        },
    );
    row(
        ui,
        tr("scroll.sensitivity"),
        t!(form, scroll.sensitivity),
        |v| tr_args("scroll.sensitivity_value", &[("value", &format!("{v:.1}"))]),
        |ui, v| {
            ui.add(egui::Slider::new(v, 1.0..=40.0).suffix(tr("scroll.sensitivity_suffix")));
        },
    );
    row(
        ui,
        tr("scroll.max_speed"),
        t!(form, scroll.max_speed),
        |v| format!("{v:.1}×"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 0.5..=30.0).suffix("×"));
        },
    );

    section(ui, tr("scroll.behavior"));
    row(
        ui,
        tr("scroll.smooth"),
        t!(form, scroll.smooth),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.enabled")),
    );
    row(
        ui,
        tr("scroll.acceleration"),
        t!(form, scroll.acceleration),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.enabled")),
    );
    row(
        ui,
        tr("scroll.accel_time"),
        t!(form, scroll.accel_time_ms),
        |v| format!("{v} ms"),
        |ui, v| {
            ui.add(egui::Slider::new(v, 100..=5000).suffix(" ms"));
        },
    );
    row(
        ui,
        tr("scroll.vertical"),
        t!(form, scroll.vertical),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.enabled")),
    );
    row(
        ui,
        tr("scroll.horizontal"),
        t!(form, scroll.horizontal),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.enabled")),
    );
    // The effective values decide what is enabled (a profile inherits the rest).
    let eff_scroll = form.effective().scroll;
    let show_ind = eff_scroll.show_indicator;
    let auto_hide = eff_scroll.auto_hide_indicator;
    row(
        ui,
        tr("scroll.indicator"),
        t!(form, scroll.show_indicator),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.show")),
    );
    row(
        ui,
        tr("scroll.auto_hide"),
        t!(form, scroll.auto_hide_indicator),
        |v| yes_no(*v),
        |ui, v| {
            ui.add_enabled_ui(show_ind, |ui| {
                ui.vertical(|ui| {
                    ui.checkbox(v, tr("scroll.auto_hide_check"));
                    ui.label(
                        egui::RichText::new(tr("scroll.auto_hide_hint"))
                            .small()
                            .weak(),
                    );
                });
            });
        },
    );
    row(
        ui,
        tr("scroll.display_time"),
        t!(form, scroll.indicator_duration_ms),
        |v| format!("{} s", *v / 1000),
        |ui, v| {
            ui.add_enabled_ui(show_ind && auto_hide, |ui| {
                let mut secs = (*v / 1000).clamp(
                    caxi_core::scroll::MIN_INDICATOR_DURATION_MS / 1000,
                    caxi_core::scroll::MAX_INDICATOR_DURATION_MS / 1000,
                );
                let r = ui.add(
                    egui::DragValue::new(&mut secs)
                        .range(
                            caxi_core::scroll::MIN_INDICATOR_DURATION_MS / 1000
                                ..=caxi_core::scroll::MAX_INDICATOR_DURATION_MS / 1000,
                        )
                        .suffix(tr("scroll.seconds_suffix")),
                );
                if r.changed() {
                    *v = secs * 1000;
                }
            });
        },
    );
    row(
        ui,
        tr("scroll.exit_on_switch"),
        t!(form, scroll.exit_on_focus_change),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.yes_switch")),
    );
    row(
        ui,
        tr("scroll.pause_typing"),
        t!(form, scroll.pass_through_in_text_fields),
        |v| yes_no(*v),
        |ui, v| bool_switch(ui, v, tr("common.yes_switch")),
    );
    hint(ui, tr("scroll.hold_hint"));

    section(ui, tr("scroll.delivery"));
    row(
        ui,
        tr("scroll.method"),
        t!(form, scroll.delivery),
        |d| delivery_name(*d).to_string(),
        |ui, v| {
            egui::ComboBox::from_id_salt(ui.scope_id().with("delivery"))
                .selected_text(delivery_name(*v))
                .show_ui(ui, |ui| {
                    for d in [
                        ScrollDelivery::WheelMessage,
                        ScrollDelivery::WheelInput,
                        ScrollDelivery::UiaPattern,
                    ] {
                        ui.selectable_value(v, d, delivery_name(d));
                    }
                });
        },
    );
    hint(ui, tr("scroll.method_hint"));
}

fn yes_no(b: bool) -> String {
    tr(if b { "common.yes" } else { "common.no" }).into()
}

pub fn weight_name(w: u16) -> String {
    tr(match w {
        0..=199 => "weight.thin",
        200..=399 => "weight.light",
        400..=499 => "weight.normal",
        500..=599 => "weight.medium",
        600..=699 => "weight.semibold",
        700..=799 => "weight.bold",
        _ => "weight.extrabold",
    })
    .into()
}

fn delivery_name(d: ScrollDelivery) -> &'static str {
    tr(match d {
        ScrollDelivery::WheelMessage => "scroll.method_message",
        ScrollDelivery::WheelInput => "scroll.method_input",
        ScrollDelivery::UiaPattern => "scroll.method_uia",
    })
}
