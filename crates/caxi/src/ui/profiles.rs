//! The "Perfis" page: list, search, enable, edit, duplicate, delete, import and
//! export. New profiles are built by [`super::wizard`].

use caxi_core::profile::{conflicts, export_profiles};
use caxi_core::{parse_site_input, Matcher, Profile};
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
    match &p.matcher {
        Matcher::App(a) => format!("Aplicativo · {}", a.exe),
        Matcher::Site(s) => match s.normalized() {
            Some((host, path)) => format!("Site · {host}{path}"),
            None => format!("Site · {}", s.host),
        },
    }
}

impl CaxiApp {
    pub fn page_profiles(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        title(ui, "Perfis", "Configurações diferentes por aplicativo ou site, ativadas sozinhas. O perfil do site vence o do aplicativo, que vence o global; cada perfil só altera o que você personalizar.");
        self.profile_toolbar(ui, ctx);
        if let Some((is_ok, m)) = &self.profile_message {
            ui.label(
                RichText::new(m)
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
                .hint_text("Pesquisar perfis")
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
                RichText::new("Perfil global").strong(),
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
                    .on_hover_text("Habilitar ou desabilitar");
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
                    r.on_hover_text("Em uso agora")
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
            hint(ui, "Nenhum perfil ainda. Use “+ Adicionar perfil”.");
        } else if !any {
            hint(ui, "Nenhum perfil corresponde à pesquisa.");
        }
    }

    fn global_profile_panel(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Perfil global").strong().size(16.0));
        ui.label("É a base de todos os outros: vale em qualquer programa sem perfil próprio. Edite-o nas páginas:");
        ui.horizontal_wrapped(|ui| {
            for (p, n) in [
                (Page::Appearance, "Aparência"),
                (Page::Shortcuts, "Atalhos"),
                (Page::Scroll, "Rolagem"),
                (Page::General, "Letras (Geral)"),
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
                .button(RichText::new("+ Adicionar perfil").strong())
                .clicked()
            {
                self.sx.stop();
                self.wizard = Some(Wizard::Kind);
            }
            let sel = self
                .selected_profile
                .filter(|i| *i < self.draft.profiles.len());
            if ui
                .add_enabled(sel.is_some(), egui::Button::new("Duplicar"))
                .clicked()
            {
                if let Some(i) = sel {
                    let mut d = self.draft.profiles[i].duplicate();
                    // Same target as the original: start disabled, no clash.
                    d.active = false;
                    self.add_profile(d);
                    self.profile_message = Some((
                        true,
                        "Cópia criada desabilitada. Mude o alvo e habilite-a.".into(),
                    ));
                }
            }
            if ui
                .add_enabled(sel.is_some(), egui::Button::new("Excluir"))
                .clicked()
            {
                self.confirm_delete = sel;
            }
            ui.menu_button("Exportar…", |ui| {
                if ui
                    .add_enabled(sel.is_some(), egui::Button::new("Perfil selecionado"))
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
                        egui::Button::new("Todos os perfis"),
                    )
                    .clicked()
                {
                    let all: Vec<&Profile> = self.draft.profiles.iter().collect();
                    self.export(ctx, export_profiles(&all), "perfis-caxi.toml".into());
                    ui.close();
                }
            });
            if ui.button("Importar…").clicked() {
                self.create_dialog(ctx, || {
                    match dialogs::pick_file_to_open("Importar perfis do Caxi") {
                        None => DialogOutcome::Cancelled,
                        Some(path) => {
                            DialogOutcome::Imported(std::fs::read_to_string(&path).map_err(|e| {
                                format!("Não foi possível ler {}: {e}", path.display())
                            }))
                        }
                    }
                });
            }
        });
        if let Some(i) = self.confirm_delete {
            if let Some(name) = self.draft.profiles.get(i).map(|p| p.name.clone()) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Excluir o perfil “{name}”?")).color(warn(ui)));
                    if ui.button("Sim, excluir").clicked() {
                        self.draft.profiles.remove(i);
                        self.selected_profile = None;
                        self.confirm_delete = None;
                    }
                    if ui.button("Cancelar").clicked() {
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
            match dialogs::pick_file_to_save("Exportar perfis do Caxi", &default_name) {
                None => DialogOutcome::Cancelled,
                Some(path) => DialogOutcome::Exported(
                    std::fs::write(&path, payload)
                        .map(|()| path.clone())
                        .map_err(|e| format!("Não foi possível gravar {}: {e}", path.display())),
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
                self.profile_message = Some((
                    true,
                    "Perfil criado. Personalize o que quiser e clique em Aplicar.".into(),
                ));
            }
            Outcome::Replace(i, app) => self.set_program(i, &app),
            Outcome::Browse => {
                self.wizard = Some(w);
                self.create_dialog(ctx, || {
                    match dialogs::pick_program("Escolher um programa") {
                        None => DialogOutcome::Cancelled,
                        Some(path) => DialogOutcome::Program(
                            caxi_windows::apps::describe(&path)
                                .ok_or_else(|| "Escolha um arquivo .exe.".to_string()),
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
                    .small_button(format!("Criar perfil para {}", c.app))
                    .clicked()
            {
                self.add_profile(app);
            }
            if let Some(site) = offer_site {
                if ui
                    .small_button(format!("Criar perfil para {}", site.name))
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
            ui.label("Nome");
            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(220.0));
            ui.checkbox(&mut p.active, "Habilitado");
        });
        for other in clashes {
            ui.label(
                RichText::new(format!(
                    "⚠ Mesmo alvo do perfil “{other}”. Só o primeiro da lista terá efeito."
                ))
                .small()
                .color(warn(ui)),
            );
        }

        ui.add_space(4.0);
        let mut choose = false;
        match &mut p.matcher {
            Matcher::App(a) => {
                ui.label(RichText::new("Identificação do aplicativo").strong());
                ui.horizontal(|ui| {
                    ui.label("Executável");
                    let typed = ui.add(
                        egui::TextEdit::singleline(&mut a.exe)
                            .hint_text("chrome.exe")
                            .desired_width(180.0),
                    );
                    if typed.changed() {
                        a.path.clear(); // the icon belonged to the old program
                    }
                    choose = ui.button("Escolher…").clicked();
                })
                .response
                .on_hover_text(a.path.as_str());
                egui::CollapsingHeader::new("Opções avançadas")
                    .id_salt(("adv", &id))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Título contém");
                            ui.add(
                                egui::TextEdit::singleline(&mut a.title_contains)
                                    .desired_width(200.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Classe da janela");
                            ui.add(
                                egui::TextEdit::singleline(&mut a.class_name).desired_width(200.0),
                            );
                        });
                    });
            }
            Matcher::Site(s) => {
                ui.label(RichText::new("Identificação do site").strong());
                let mut tidy = false;
                ui.horizontal(|ui| {
                    ui.label("Endereço");
                    tidy |= ui
                        .add(
                            egui::TextEdit::singleline(&mut s.host)
                                .hint_text("youtube.com")
                                .desired_width(200.0),
                        )
                        .lost_focus();
                });
                ui.horizontal(|ui| {
                    ui.label("Só este caminho (opcional)");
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
                ui.checkbox(&mut subdomains, "Incluir subdomínios");
                s.exact_host = !subdomains;
                if let Err(e) = parse_site_input(&s.host) {
                    ui.label(RichText::new(e.message()).small().color(err(ui)));
                }
                hint(ui, "O site é lido da barra de endereços do navegador, não do título da janela. Sem endereço legível, vale o perfil do navegador.");
            }
        }

        ui.add_space(6.0);
        row(
            ui,
            "Caxi neste contexto",
            Target::Override {
                value: &mut p.overrides.enabled,
                inherited: &true,
            },
            |v| {
                if *v {
                    "ativado".into()
                } else {
                    "desativado".into()
                }
            },
            |ui, v| bool_switch(ui, v, "Ativado"),
        );
        ui.label(
            RichText::new(format!(
                "{} opção(ões) personalizada(s) neste perfil.",
                p.overrides.count()
            ))
            .small()
            .weak(),
        );

        egui::CollapsingHeader::new("Aparência das etiquetas")
            .id_salt(("pa", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                appearance_form(ui, &mut f, &mut self.preview_request);
            });
        egui::CollapsingHeader::new("Letras")
            .id_salt(("pl", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                alphabet_form(ui, &mut f);
            });
        egui::CollapsingHeader::new("Atalhos")
            .id_salt(("ps", &id))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                shortcuts_form(ui, &mut self.sx, &mut f, !is_site);
            });
        egui::CollapsingHeader::new("Rolagem")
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
