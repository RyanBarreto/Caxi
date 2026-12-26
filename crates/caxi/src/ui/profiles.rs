//! The "Perfis" page: list, search, enable, edit, duplicate, delete, import and
//! export. New profiles are built by [`super::wizard`].

use caxi_core::i18n::{language, tr, tr_args};
use caxi_core::profile::{conflicts, export_profiles};
use caxi_core::{parse_site_input, Matcher, Message, Profile};
use caxi_windows::dialogs;
use eframe::egui::{self, RichText, Ui};

use super::forms::{alphabet_form, appearance_form, scroll_form, shortcuts_form, Form};
use super::pages::title;
use super::theme::{err, ok, warn};
use super::widgets::*;
use super::wizard::{self, profile_for, Env, Outcome, Picker, Wizard};
use crate::app::{CaxiApp, DialogOutcome, Page};

const LIST_WIDTH: f32 = 210.0;

fn target_of(p: &Profile) -> String {
    let (key, target) = match &p.matcher {
        Matcher::App(a) => ("profiles.target_app", a.exe.clone()),
        Matcher::Site(s) => (
            "profiles.target_site",
            match s.normalized() {
                Some((host, path)) => format!("{host}{path}"),
                None => s.host.clone(),
            },
        ),
    };
    tr_args(key, &[("target", &target)])
}

impl CaxiApp {
    pub fn page_profiles(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        title(ui, tr("nav.profiles"), tr("profiles.subtitle"));
        self.profile_toolbar(ui, ctx);
        if let Some((is_ok, m)) = &self.profile_message {
            ui.label(
                RichText::new(m.text())
                    .color(if *is_ok { ok(ui) } else { err(ui) })
                    .small(),
            );
        }
        self.context_shortcuts(ui);
        ui.add_space(6.0);

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(LIST_WIDTH);
                self.profile_list(ui);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                match self
                    .selected_profile
                    .filter(|i| *i < self.draft.profiles.len())
                {
                    None => self.global_profile_panel(ui),
                    Some(i) => self.profile_editor(ui, ctx, i),
                }
            });
        });
        self.profile_wizard(ctx);
    }

    fn profile_list(&mut self, ui: &mut Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.profile_search)
                .hint_text(tr("profiles.search"))
                .desired_width(LIST_WIDTH),
        );
        let in_use = |p: &Profile| {
            self.context.as_ref().is_some_and(|c| {
                c.app_profile_id.as_ref() == Some(&p.id)
                    || c.site_profile_id.as_ref() == Some(&p.id)
            })
        };
        if ui
            .selectable_label(
                self.selected_profile.is_none(),
                RichText::new(tr("profiles.global")).strong(),
            )
            .clicked()
        {
            self.selected_profile = None;
            self.sx.stop();
        }
        let query = self.profile_search.trim().to_lowercase();
        let mut any = false;
        for i in 0..self.draft.profiles.len() {
            let p = &self.draft.profiles[i];
            let detail = target_of(p);
            if !query.is_empty()
                && !p.name.to_lowercase().contains(&query)
                && !detail.to_lowercase().contains(&query)
            {
                continue;
            }
            any = true;
            let used = in_use(p);
            let clash = !conflicts(&self.draft.profiles, i).is_empty();
            let p = &mut self.draft.profiles[i];
            ui.horizontal(|ui| {
                ui.checkbox(&mut p.active, "")
                    .on_hover_text(tr("profiles.toggle_tooltip"));
                let path = match &p.matcher {
                    Matcher::App(a) => a.path.as_str(),
                    Matcher::Site(_) => "",
                };
                self.icons.show(ui, path, &p.name);
                let mut mark = String::new();
                if used {
                    mark.push_str(" •");
                }
                if clash {
                    mark.push_str(" ⚠");
                }
                let title = format!("{}{mark}", p.name);
                let selected = self.selected_profile == Some(i);
                let r = entry(ui, selected, &title, &detail, !p.active);
                let r = if used {
                    r.on_hover_text(tr("profiles.in_use"))
                } else {
                    r
                };
                if r.clicked() {
                    self.selected_profile = Some(i);
                    self.sx.stop();
                }
            });
        }
        if self.draft.profiles.is_empty() {
            hint(ui, tr("profiles.none"));
        } else if !any {
            hint(ui, tr("profiles.no_match"));
        }
    }

    fn global_profile_panel(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr("profiles.global")).strong().size(16.0));
        ui.label(tr("profiles.global_info"));
        ui.horizontal_wrapped(|ui| {
            for (p, n) in [
                (Page::Appearance, tr("nav.appearance")),
                (Page::Shortcuts, tr("nav.shortcuts")),
                (Page::Scroll, tr("nav.scroll")),
                (Page::General, tr("profiles.letters_link")),
            ] {
                if ui.link(n).clicked() {
                    self.page = p;
                }
            }
        });
    }

    fn profile_toolbar(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(RichText::new(tr("profiles.add")).strong())
                .clicked()
            {
                self.sx.stop();
                self.wizard = Some(Wizard::Kind);
            }
            let sel = self
                .selected_profile
                .filter(|i| *i < self.draft.profiles.len());
            if ui
                .add_enabled(sel.is_some(), egui::Button::new(tr("profiles.duplicate")))
                .clicked()
            {
                if let Some(i) = sel {
                    let mut d = self.draft.profiles[i].duplicate(language());
                    // Same target as the original: start disabled, no clash.
                    d.active = false;
                    self.add_profile(d);
                    self.profile_message = Some((true, Message::new("profiles.duplicated")));
                }
            }
            if ui
                .add_enabled(sel.is_some(), egui::Button::new(tr("profiles.delete")))
                .clicked()
            {
                self.confirm_delete = sel;
            }
            ui.menu_button(tr("profiles.export"), |ui| {
                if ui
                    .add_enabled(
                        sel.is_some(),
                        egui::Button::new(tr("profiles.export_selected")),
                    )
                    .clicked()
                {
                    if let Some(i) = sel {
                        let p = &self.draft.profiles[i];
                        let name = format!(
                            "{}.toml",
                            p.name
                                .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_")
                        );
                        self.export(ctx, export_profiles(&[p]), name);
                    }
                    ui.close();
                }
                if ui
                    .add_enabled(
                        !self.draft.profiles.is_empty(),
                        egui::Button::new(tr("profiles.export_all")),
                    )
                    .clicked()
                {
                    let all: Vec<&Profile> = self.draft.profiles.iter().collect();
                    self.export(
                        ctx,
                        export_profiles(&all),
                        tr("profiles.export_file").into(),
                    );
                    ui.close();
                }
            });
            if ui.button(tr("profiles.import")).clicked() {
                self.create_dialog(ctx, || {
                    match dialogs::pick_file_to_open(tr("profiles.import_title")) {
                        None => DialogOutcome::Cancelled,
                        Some(path) => {
                            DialogOutcome::Imported(std::fs::read_to_string(&path).map_err(|e| {
                                Message::new("error.read_file")
                                    .arg("path", path.display())
                                    .arg("error", e)
                            }))
                        }
                    }
                });
            }
        });
        if let Some(i) = self.confirm_delete {
            if let Some(name) = self.draft.profiles.get(i).map(|p| p.name.clone()) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr_args("profiles.confirm_delete", &[("name", &name)]))
                            .color(warn(ui)),
                    );
                    if ui.button(tr("profiles.confirm_delete_yes")).clicked() {
                        self.draft.profiles.remove(i);
                        self.selected_profile = None;
                        self.confirm_delete = None;
                    }
                    if ui.button(tr("common.cancel")).clicked() {
                        self.confirm_delete = None;
                    }
                });
            } else {
                self.confirm_delete = None;
            }
        }
    }

    fn export(&mut self, ctx: &egui::Context, payload: String, default_name: String) {
        self.create_dialog(ctx, move || {
            match dialogs::pick_file_to_save(tr("profiles.export_title"), &default_name) {
                None => DialogOutcome::Cancelled,
                Some(path) => DialogOutcome::Exported(
                    std::fs::write(&path, payload)
                        .map(|()| path.clone())
                        .map_err(|e| {
                            Message::new("error.write_file")
                                .arg("path", path.display())
                                .arg("error", e)
                        }),
                ),
            }
        });
    }

    fn add_profile(&mut self, p: Profile) {
        self.draft.profiles.push(p);
        self.selected_profile = Some(self.draft.profiles.len() - 1);
        self.profile_search.clear();
        self.confirm_delete = None;
        self.profile_message = None;
    }

    fn profile_wizard(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.wizard.take() else {
            return;
        };
        let recent = self
            .context
            .as_ref()
            .map_or(&[][..], |c| c.recent.as_slice());
        let outcome = wizard::show(
            ctx,
            &mut w,
            &mut Env {
                icons: &mut self.icons,
                profiles: &self.draft.profiles,
                recent,
                current_site: &mut self.current_site,
                cmds: &mut self.sx.cmds,
            },
        );
        match outcome {
            Outcome::Open => self.wizard = Some(w),
            Outcome::Close => {}
            Outcome::Create(p) => {
                self.add_profile(*p);
                self.profile_message = Some((true, Message::new("profiles.created")));
            }
            Outcome::Replace(i, app) => self.set_program(i, &app),
            Outcome::Browse => {
                self.wizard = Some(w);
                self.create_dialog(ctx, || {
                    match dialogs::pick_program(tr("profiles.pick_program")) {
                        None => DialogOutcome::Cancelled,
                        Some(path) => DialogOutcome::Program(
                            caxi_windows::apps::describe(&path)
                                .ok_or_else(|| Message::new("profiles.need_exe")),
                        ),
                    }
                });
            }
        }
    }

    fn set_program(&mut self, i: usize, app: &caxi_core::AppEntry) {
        if let Some(p) = self.draft.profiles.get_mut(i) {
            if let Matcher::App(a) = &mut p.matcher {
                a.exe = app.exe.clone();
                a.path = app.path.clone();
            }
        }
    }

    /// The program chosen with "Procurar…".
    pub fn program_chosen(&mut self, app: caxi_core::AppEntry) {
        match self.wizard.take() {
            Some(Wizard::App(p)) => match p.target {
                Some(i) => self.set_program(i, &app),
                None => self.add_profile(profile_for(&app)),
            },
            // The dialog was closed meanwhile: the choice is dropped.
            other => self.wizard = other,
        }
    }

    /// "Criar perfil para o programa/site que você estava usando".
    fn context_shortcuts(&mut self, ui: &mut Ui) {
        let Some(c) = self.context.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            let exists = |wanted: &Matcher| {
                self.draft
                    .profiles
                    .iter()
                    .any(|p| caxi_core::profile::same_target(&p.matcher, wanted))
            };
            let name = c.app.trim_end_matches(".exe");
            let app = Profile::new_app(name, &c.app);
            let site = c.site.as_ref().map(|s| Profile::new_site(s, s));
            let offer_app = !c.app.is_empty() && !exists(&app.matcher);
            let offer_site = site.filter(|p| !exists(&p.matcher));
            if offer_app
                && ui
                    .small_button(tr_args("profiles.create_for", &[("name", &c.app)]))
                    .clicked()
            {
                self.add_profile(app);
            }
            if let Some(site) = offer_site {
                if ui
                    .small_button(tr_args("profiles.create_for", &[("name", &site.name)]))
                    .clicked()
                {
                    self.add_profile(site);
                }
            }
        });
    }

    fn profile_editor(&mut self, ui: &mut Ui, ctx: &egui::Context, i: usize) {
        let base = self.draft.global.clone();
        let clashes: Vec<String> = conflicts(&self.draft.profiles, i)
            .into_iter()
            .map(|j| self.draft.profiles[j].name.clone())
            .collect();
        let p = &mut self.draft.profiles[i];
        let is_site = p.is_site();
        let id = p.id.clone();
        ui.horizontal(|ui| {
            ui.label(tr("profiles.name"));
            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(220.0));
            ui.checkbox(&mut p.active, tr("profiles.enabled"));
        });
        for other in clashes {
            ui.label(
                RichText::new(tr_args("profiles.clash", &[("name", &other)]))
                    .small()
                    .color(warn(ui)),
            );
        }

        ui.add_space(4.0);
        let mut choose = false;
        match &mut p.matcher {
            Matcher::App(a) => {
                ui.label(RichText::new(tr("profiles.app_identity")).strong());
                ui.horizontal(|ui| {
                    ui.label(tr("profiles.executable"));
                    let typed = ui.add(
                        egui::TextEdit::singleline(&mut a.exe)
                            .hint_text("chrome.exe")
                            .desired_width(180.0),
                    );
                    if typed.changed() {
                        a.path.clear(); // the icon belonged to the old program
                    }
                    choose = ui.button(tr("profiles.choose")).clicked();
                })
                .response
                .on_hover_text(a.path.as_str());
                egui::CollapsingHeader::new(tr("profiles.advanced"))
                    .id_salt(("adv", &id))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(tr("profiles.title_contains"));
                            ui.add(
                                egui::TextEdit::singleline(&mut a.title_contains)
                                    .desired_width(200.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(tr("profiles.window_class"));
                            ui.add(
                                egui::TextEdit::singleline(&mut a.class_name).desired_width(200.0),
                            );
                        });
                    });
            }
            Matcher::Site(s) => {
                ui.label(RichText::new(tr("profiles.site_identity")).strong());
                let mut tidy = false;
                ui.horizontal(|ui| {
                    ui.label(tr("profiles.address"));
                    tidy |= ui
                        .add(
                            egui::TextEdit::singleline(&mut s.host)
                                .hint_text("youtube.com")
                                .desired_width(200.0),
                        )
                        .lost_focus();
                });
                ui.horizontal(|ui| {
                    ui.label(tr("profiles.path_only"));
                    ui.add(
                        egui::TextEdit::singleline(&mut s.path_prefix)
                            .hint_text("/r/rust")
                            .desired_width(200.0),
                    );
                });
                // A pasted full address is split into its two fields.
                if tidy {
                    if let Ok((host, path)) = parse_site_input(&s.host) {
                        s.host = host;
                        if s.path_prefix.trim().is_empty() {
                            s.path_prefix = path;
                        }
                    }
                }
                let mut subdomains = !s.exact_host;
                ui.checkbox(&mut subdomains, tr("profiles.subdomains"));
                s.exact_host = !subdomains;
                if let Err(e) = parse_site_input(&s.host) {
                    ui.label(RichText::new(e.message().text()).small().color(err(ui)));
                }
                hint(ui, tr("profiles.site_hint"));
            }
        }

        ui.add_space(6.0);
        row(
            ui,
            tr("profiles.caxi_here"),
            Target::Override {
                value: &mut p.overrides.enabled,
                inherited: &true,
            },
            |v| {
                if *v {
                    tr("common.enabled_value").into()
                } else {
                    tr("common.disabled_value").into()
                }
            },
            |ui, v| bool_switch(ui, v, tr("profiles.caxi_on")),
        );
        ui.label(
            RichText::new({
                let count = p.overrides.count();
                let key = if count == 1 {
                    "profiles.options_one"
                } else {
                    "profiles.options_other"
                };
                tr_args(key, &[("count", &count.to_string())])
            })
            .small()
            .weak(),
        );

        egui::CollapsingHeader::new(tr("profiles.label_appearance"))
            .id_salt(("pa", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                appearance_form(ui, &mut f, &mut self.preview_request);
            });
        egui::CollapsingHeader::new(tr("profiles.letters"))
            .id_salt(("pl", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                alphabet_form(ui, &mut f);
            });
        egui::CollapsingHeader::new(tr("nav.shortcuts"))
            .id_salt(("ps", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                shortcuts_form(ui, &mut self.sx, &mut f, !is_site);
            });
        egui::CollapsingHeader::new(tr("nav.scroll"))
            .id_salt(("pr", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                scroll_form(ui, &mut f);
            });
        if choose {
            self.wizard = Some(Wizard::App(Box::new(Picker::new(ctx, Some(i)))));
        }
    }
}
