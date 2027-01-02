//! The pages of the settings window.

use crate::text;
use caxi_core::i18n::{tr, tr_args};
use caxi_core::{Language, LanguagePreference};
use eframe::egui::{self, Color32, RichText, Ui};

use super::forms::{alphabet_form, appearance_form, scroll_form, shortcuts_form, Form};
use super::widgets::*;
use crate::app::CaxiApp;

pub(super) fn title(ui: &mut Ui, t: &str, subtitle: &str) {
    ui.add_space(6.0);
    ui.heading(t);
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).weak());
    }
    ui.add_space(6.0);
}

/// Per hotkey: "press X to …" and the name of the action.
const KINDS: [(&str, &str); 3] = [
    ("general.press_hint", "hotkey.kind_hint"),
    ("general.press_taskbar", "hotkey.kind_taskbar"),
    ("general.press_scroll", "hotkey.kind_scroll"),
];

impl CaxiApp {
    // ───────────── Geral ─────────────

    pub fn page_general(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.general"), tr("general.subtitle"));

        let mut dismiss = false;
        for n in &self.notices {
            let text = tr_args("general.notice", &[("text", &n.text())]);
            ui.label(RichText::new(text).color(warn(ui)).small());
            dismiss = true;
        }
        if dismiss && ui.small_button(tr("general.dismiss_notices")).clicked() {
            self.notices.clear();
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (label, color) = if self.enabled {
                    (tr("status.active"), ok(ui))
                } else {
                    (tr("status.disabled"), Color32::GRAY)
                };
                ui.label(RichText::new("•").color(color).size(22.0));
                ui.label(RichText::new(label).size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = if self.enabled {
                        tr("general.disable")
                    } else {
                        tr("general.enable")
                    };
                    if ui.button(b).clicked() {
                        self.send(caxi_windows::Command::SetEnabled(!self.enabled));
                    }
                });
            });
            if self.enabled {
                for (i, (press, action)) in KINDS.iter().enumerate() {
                    match (&self.active_hotkeys[i], &self.hotkey_problems[i]) {
                        (Some(h), _) => {
                            ui.label(tr_args(press, &[("hotkey", &text::hotkey(h))]));
                        }
                        (None, Some(p)) => {
                            ui.label(RichText::new(p.text()).color(err(ui)));
                        }
                        (None, None) => {
                            let text = tr_args("general.registering", &[("action", tr(action))]);
                            ui.label(RichText::new(text).weak());
                        }
                    }
                }
            } else {
                ui.label(RichText::new(tr("general.released")).weak());
            }
            if self.scroll_active {
                ui.label(RichText::new(tr("general.scroll_active")).color(ok(ui)));
            }
            if let Some(c) = &self.context {
                let app = if c.app.is_empty() { "—" } else { &c.app };
                let profile = c.site_profile.as_ref().or(c.app_profile.as_ref());
                let profile = profile.map_or_else(|| tr("general.context_global"), |s| s.as_str());
                let t = match &c.site {
                    Some(site) => tr_args(
                        "general.context_site",
                        &[("app", app), ("site", site), ("profile", profile)],
                    ),
                    None => tr_args("general.context", &[("app", app), ("profile", profile)]),
                };
                ui.label(RichText::new(t).small().weak());
            }
            if let Some((is_ok, msg)) = &self.last_result {
                ui.label(
                    RichText::new(tr_args("general.last_action", &[("message", &msg.text())]))
                        .color(if *is_ok { ok(ui) } else { warn(ui) })
                        .small(),
                );
            }
        });

        self.language_section(ui);

        section(ui, tr("general.letters_section"));
        alphabet_form(ui, &mut Form::Direct(&mut self.draft.global));

        section(ui, tr("general.startup_section"));
        let mut auto = self.saved.start_with_windows;
        if ui.checkbox(&mut auto, tr("general.autostart")).changed() {
            self.set_autostart(auto);
        }
        if let Some(e) = &self.autostart_error {
            ui.label(RichText::new(e.text()).color(err(ui)).small());
        }

        ui.add_space(14.0);
        ui.separator();
        ui.horizontal(|ui| {
            let hide = if self.tray_available {
                tr("general.hide_tray")
            } else {
                tr("general.minimize")
            };
            let ctx = ui.ctx().clone();
            if ui.button(hide).clicked() {
                self.hide_or_minimize(&ctx);
            }
            if ui.button(tr("general.quit")).clicked() {
                self.quit_app(&ctx);
            }
        });
        hint(
            ui,
            if self.tray_available {
                tr("general.close_keeps_running")
            } else {
                tr("general.no_tray")
            },
        );
    }

    /// Manual choice of language. Takes effect at once, without "Apply".
    fn language_section(&mut self, ui: &mut Ui) {
        let title = section(ui, tr("language.label"));
        let auto = match self.detected_language {
            Some(l) => tr_args(
                "language.automatic_detected",
                &[("language", l.native_name())],
            ),
            None => tr("language.automatic").to_string(),
        };
        let mut choice = self.saved.language;
        let selected = match choice {
            LanguagePreference::Auto => auto.clone(),
            LanguagePreference::Fixed(l) => l.native_name().to_string(),
        };
        let width = ui.available_width().min(340.0);
        egui::ComboBox::from_id_salt("language")
            .width(width)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, LanguagePreference::Auto, auto);
                for l in Language::all() {
                    let fixed = LanguagePreference::Fixed(l);
                    ui.selectable_value(&mut choice, fixed, l.native_name());
                }
            })
            .response
            .labelled_by(title.id);
        hint(ui, tr("language.hint"));
        if choice != self.saved.language {
            self.set_language_preference(choice);
            ui.ctx().request_repaint();
        }
    }

    // ───────────── Aparência / Atalhos / Rolagem (perfil global) ─────────────

    pub fn page_appearance(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.appearance"), tr("appearance.subtitle"));
        self.theme_section(ui);
        ui.add_space(6.0);
        ui.heading(tr("appearance.labels"));
        appearance_form(
            ui,
            &mut Form::Direct(&mut self.draft.global),
            &mut self.preview_request,
        );
    }

    /// "Tema da interface": independent of the hint-label colours below.
    fn theme_section(&mut self, ui: &mut Ui) {
        ui.heading(tr("appearance.theme"));
        let mut mode = self.draft.theme;
        ui.horizontal_wrapped(|ui| {
            for m in caxi_core::ThemeMode::ALL {
                ui.radio_value(&mut mode, m, tr(m.label_key()));
            }
        });
        ui.label(RichText::new(tr("appearance.theme_hint")).small().weak());
        if mode != self.draft.theme {
            let ctx = ui.ctx().clone();
            self.set_theme(&ctx, mode);
        }
    }

    pub fn page_shortcuts(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.shortcuts"), tr("shortcuts.subtitle"));
        shortcuts_form(
            ui,
            &mut self.sx,
            &mut Form::Direct(&mut self.draft.global),
            true,
        );
    }

    pub fn page_scroll(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.scroll"), tr("scroll.subtitle"));
        let key = self.draft.global.scroll_toggle_hotkey;
        hint(
            ui,
            &tr_args("scroll.intro", &[("hotkey", &text::hotkey(&key))]),
        );
        scroll_form(ui, &mut Form::Direct(&mut self.draft.global));
    }

    // ───────────── Integração com Windows ─────────────

    pub fn page_windows(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.windows"), tr("windows.subtitle"));
        section(ui, tr("windows.taskbar"));
        ui.checkbox(
            &mut self.draft.include_taskbar,
            tr("windows.include_taskbar"),
        );
        ui.checkbox(&mut self.draft.taskbar_follow_up, tr("windows.follow_up"));
        hint(ui, tr("windows.taskbar_hint"));
        hint(ui, tr("windows.start_menu_hint"));
        hint(ui, tr("windows.auto_hide_hint"));
        match self.saved.global.right_click_key.key() {
            Some(k) => {
                let key = text::hotkey(&caxi_core::Hotkey::single(k));
                hint(ui, &tr_args("windows.right_click_tip", &[("key", &key)]));
            }
            None => hint(ui, tr("windows.right_click_tip_off")),
        }

        section(ui, tr("windows.compatibility"));
        ui.checkbox(
            &mut self.draft.synthetic_click_fallback,
            tr("windows.real_click"),
        );
        hint(ui, tr("windows.real_click_hint"));

        section(ui, tr("windows.tray"));
        ui.label(if self.tray_available {
            RichText::new(tr("windows.tray_on")).color(ok(ui))
        } else {
            RichText::new(tr("windows.tray_off")).color(warn(ui))
        });
        hint(ui, tr("windows.admin_hint"));
    }

    // ───────────── Avançado ─────────────

    pub fn page_advanced(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.advanced"), "");
        section(ui, tr("advanced.files"));
        let path = self.store.path().display().to_string();
        ui.label(tr_args("advanced.config", &[("path", &path)]));
        if let Some(dir) = self.store.path().parent() {
            let log = dir.join("caxi.log").display().to_string();
            ui.label(tr_args("advanced.log", &[("path", &log)]));
            if ui.button(tr("advanced.open_folder")).clicked() {
                // Absolute path so a stray explorer.exe next to Caxi or in the
                // current directory can never be picked up instead.
                let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
                let explorer = std::path::Path::new(&windir).join("explorer.exe");
                let _ = std::process::Command::new(explorer).arg(dir).spawn();
            }
        }
        hint(ui, tr("advanced.clickless_hint"));

        section(ui, tr("advanced.restore"));
        if !self.confirm_reset {
            if ui.button(tr("advanced.restore_all")).clicked() {
                self.confirm_reset = true;
            }
        } else {
            ui.label(RichText::new(tr("advanced.restore_warning")).color(warn(ui)));
            ui.horizontal(|ui| {
                if ui.button(tr("advanced.restore_confirm")).clicked() {
                    self.confirm_reset = false;
                    self.reset_everything();
                }
                if ui.button(tr("common.cancel")).clicked() {
                    self.confirm_reset = false;
                }
            });
        }
    }

    // ───────────── Sobre ─────────────

    pub fn page_about(&mut self, ui: &mut Ui) {
        title(ui, tr("nav.about"), "");
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), egui::vec2(72.0, 72.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("Caxi").strong().size(26.0));
                ui.label(tr_args(
                    "about.version",
                    &[("version", env!("CARGO_PKG_VERSION"))],
                ));
                ui.label(RichText::new(tr("about.tagline")).weak());
            });
        });
        ui.add_space(10.0);
        ui.label(tr("about.description"));
        hint(ui, tr("about.privacy"));
        section(ui, tr("about.default_shortcuts"));
        let g = &self.saved.global;
        for (what, k) in [
            ("shortcuts.show_labels", g.hint_hotkey),
            ("shortcuts.taskbar_labels", g.taskbar_hotkey),
            ("about.scroll_mode", g.scroll_toggle_hotkey),
        ] {
            ui.label(tr_args(
                "about.shortcut_line",
                &[("action", tr(what)), ("hotkey", &text::hotkey(&k))],
            ));
        }
        if let Some(k) = g.right_click_key.key() {
            let key = text::hotkey(&caxi_core::Hotkey::single(k));
            ui.label(tr_args(
                "about.shortcut_line",
                &[("action", tr("shortcuts.right_click")), ("hotkey", &key)],
            ));
        }
    }
}
