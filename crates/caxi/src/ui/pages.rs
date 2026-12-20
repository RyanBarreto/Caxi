//! The pages of the settings window.

use caxi_core::profile::{export_profiles, templates};
use caxi_core::{Matcher, Profile};
use caxi_windows::dialogs;
use eframe::egui::{self, Color32, RichText, Ui};

use super::forms::{alphabet_form, appearance_form, scroll_form, shortcuts_form, Form};
use super::widgets::*;
use crate::app::{CaxiApp, DialogOutcome, Page};

fn title(ui: &mut Ui, t: &str, subtitle: &str) {
    ui.add_space(6.0);
    ui.heading(t);
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).weak());
    }
    ui.add_space(6.0);
}

const KIND_NAMES: [&str; 3] = [
    "mostrar etiquetas",
    "etiquetas da barra de tarefas",
    "ativar a rolagem",
];

impl CaxiApp {
    // ───────────── Geral ─────────────

    pub fn page_general(&mut self, ui: &mut Ui) {
        title(ui, "Geral", "Navegação universal pelo teclado.");

        let mut dismiss = false;
        for n in &self.notices {
            ui.label(RichText::new(format!("Aviso: {n}")).color(warn(ui)).small());
            dismiss = true;
        }
        if dismiss && ui.small_button("Dispensar avisos").clicked() {
            self.notices.clear();
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (label, color) = if self.enabled {
                    ("Ativo", ok(ui))
                } else {
                    ("Desativado", Color32::GRAY)
                };
                ui.label(RichText::new("●").color(color).size(22.0));
                ui.label(RichText::new(label).size(20.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = if self.enabled { "Desativar" } else { "Ativar" };
                    if ui.button(b).clicked() {
                        self.send(caxi_windows::Command::SetEnabled(!self.enabled));
                    }
                });
            });
            if self.enabled {
                for (i, name) in KIND_NAMES.iter().enumerate() {
                    match (&self.active_hotkeys[i], &self.hotkey_problems[i]) {
                        (Some(h), _) => {
                            ui.label(format!("Pressione {h} para {name}."));
                        }
                        (None, Some(p)) => {
                            ui.label(RichText::new(p).color(err(ui)));
                        }
                        (None, None) => {
                            ui.label(
                                RichText::new(format!("Atalho para {name}: registrando…")).weak(),
                            );
                        }
                    }
                }
            } else {
                ui.label(RichText::new("Os atalhos estão liberados para outros programas.").weak());
            }
            if self.scroll_active {
                ui.label(RichText::new("Modo de rolagem ativo.").color(ok(ui)));
            }
            if let Some(c) = &self.context {
                let mut t = format!("Contexto: {}", if c.app.is_empty() { "—" } else { &c.app });
                if let Some(s) = &c.site {
                    t.push_str(&format!(" · {s}"));
                }
                let profile = c.site_profile.as_ref().or(c.app_profile.as_ref());
                t.push_str(&format!(
                    " · perfil: {}",
                    profile.map_or("global", |s| s.as_str())
                ));
                ui.label(RichText::new(t).small().weak());
            }
            if let Some((is_ok, msg)) = &self.last_result {
                ui.label(
                    RichText::new(format!("Última ação: {msg}"))
                        .color(if *is_ok { ok(ui) } else { warn(ui) })
                        .small(),
                );
            }
        });

        section(ui, "Letras das etiquetas (perfil global)");
        alphabet_form(ui, &mut Form::Direct(&mut self.draft.global));

        section(ui, "Inicialização");
        let mut auto = self.saved.start_with_windows;
        if ui
            .checkbox(
                &mut auto,
                "Iniciar o Caxi com o Windows (na bandeja, sem abrir a janela)",
            )
            .changed()
        {
            self.set_autostart(auto);
        }
        if let Some(e) = &self.autostart_error {
            ui.label(RichText::new(e).color(err(ui)).small());
        }

        ui.add_space(14.0);
        ui.separator();
        ui.horizontal(|ui| {
            let hide = if self.tray_available {
                "Ocultar na bandeja"
            } else {
                "Minimizar"
            };
            let ctx = ui.ctx().clone();
            if ui.button(hide).clicked() {
                self.hide_or_minimize(&ctx);
            }
            if ui.button("Encerrar Caxi").clicked() {
                self.quit_app(&ctx);
            }
        });
        hint(
            ui,
            if self.tray_available {
                "Fechar a janela mantém o Caxi em execução na bandeja do sistema."
            } else {
                "Bandeja do sistema indisponível: fechar a janela apenas a minimiza."
            },
        );
    }

    // ───────────── Aparência / Atalhos / Rolagem (perfil global) ─────────────

    pub fn page_appearance(&mut self, ui: &mut Ui) {
        title(ui, "Aparência", "Tema da janela de configurações e aparência das etiquetas. As etiquetas valem para o perfil global; perfis podem mudar isso em Perfis.");
        self.theme_section(ui);
        ui.add_space(6.0);
        ui.heading("Etiquetas");
        appearance_form(
            ui,
            &mut Form::Direct(&mut self.draft.global),
            &mut self.preview_request,
        );
    }

    /// "Tema da interface": independent of the hint-label colours below.
    fn theme_section(&mut self, ui: &mut Ui) {
        ui.heading("Tema da interface");
        let mut mode = self.draft.theme;
        ui.horizontal(|ui| {
            for m in caxi_core::ThemeMode::ALL {
                ui.radio_value(&mut mode, m, m.label());
            }
        });
        ui.label(
            RichText::new("Muda só esta janela; as cores das etiquetas não são afetadas.")
                .small()
                .weak(),
        );
        if mode != self.draft.theme {
            let ctx = ui.ctx().clone();
            self.set_theme(&ctx, mode);
        }
    }

    pub fn page_shortcuts(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Atalhos",
            "Combinações globais e teclas do modo de rolagem.",
        );
        shortcuts_form(
            ui,
            &mut self.sx,
            &mut Form::Direct(&mut self.draft.global),
            true,
        );
    }

    pub fn page_scroll(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Rolagem",
            "Role páginas, documentos e listas sem o mouse.",
        );
        let key = self.draft.global.scroll_toggle_hotkey;
        hint(ui, &format!(
            "Pressione {key} para entrar no modo de rolagem. Depois use as teclas configuradas em Atalhos (padrão: J K H L, velocidades 1–4, Esc para sair)."
        ));
        scroll_form(ui, &mut Form::Direct(&mut self.draft.global));
    }

    // ───────────── Integração com Windows ─────────────

    pub fn page_windows(&mut self, ui: &mut Ui) {
        title(
            ui,
            "Integração com Windows",
            "Barra de tarefas, menus do sistema e bandeja.",
        );
        section(ui, "Barra de tarefas");
        ui.checkbox(
            &mut self.draft.include_taskbar,
            "Incluir a barra de tarefas nas etiquetas da janela ativa",
        );
        ui.checkbox(&mut self.draft.taskbar_follow_up, "Etiquetar automaticamente o menu aberto (Iniciar, ícones ocultos, configurações rápidas…)");
        hint(ui, "O atalho exclusivo da barra de tarefas (Atalhos) funciona com qualquer programa em primeiro plano e mostra o Menu Iniciar, a pesquisa, apps fixados e abertos, ícones da bandeja, relógio, configurações rápidas, notificações e Visão de tarefas.");
        hint(ui, "Barra com ocultação automática: o Caxi a revela com Win+T e devolve o foco ao cancelar. Há uma barra por monitor quando o Windows está configurado assim; todas são etiquetadas.");
        hint(ui, "Dica: mantenha Shift pressionado ao completar uma etiqueta para clicar com o botão direito (por exemplo, no menu de contexto de um ícone da bandeja).");

        section(ui, "Diagnóstico");
        ui.checkbox(
            &mut self.draft.diagnostics,
            "Registrar diagnóstico do menu Iniciar e da Pesquisa (caxi-diagnostico.log)",
        );
        hint(ui, "Desligado por padrão. O arquivo fica na mesma pasta da configuração (%APPDATA%\\Caxi) e não contém textos digitados, pesquisas, títulos de janelas nem nomes de itens. Também pode ser ligado com o argumento --diagnostico, a variável CAXI_DIAG=1 ou um arquivo vazio chamado caxi-diagnostico.on nessa pasta.");

        section(ui, "Compatibilidade");
        ui.checkbox(
            &mut self.draft.synthetic_click_fallback,
            "Usar clique real do mouse como último recurso",
        );
        hint(ui, "Por padrão o Caxi só usa recursos de acessibilidade (Invoke, Toggle, Select…) e foco. Esta opção move o ponteiro e envia um clique real quando nada mais funciona. Não funciona em janelas executadas como administrador.");

        section(ui, "Bandeja do sistema");
        ui.label(if self.tray_available {
            RichText::new("Ícone da bandeja ativo.").color(ok(ui))
        } else {
            RichText::new("Ícone da bandeja indisponível: a janela só é minimizada ao fechar.")
                .color(warn(ui))
        });
        hint(ui, "O Caxi não exige privilégios de administrador. Janelas de programas executados como administrador não podem ser lidas por um programa comum (limitação do Windows).");
    }

    // ───────────── Avançado ─────────────

    pub fn page_advanced(&mut self, ui: &mut Ui) {
        title(ui, "Avançado", "");
        section(ui, "Arquivos");
        ui.label(format!("Configuração: {}", self.store.path().display()));
        if let Some(dir) = self.store.path().parent() {
            ui.label(format!(
                "Registro (log): {}",
                dir.join("caxi.log").display()
            ));
            if ui.button("Abrir a pasta").clicked() {
                let _ = std::process::Command::new("explorer").arg(dir).spawn();
            }
        }
        hint(ui, "As configurações antigas do Clickless são importadas automaticamente na primeira execução; os arquivos antigos nunca são apagados.");

        section(ui, "Restaurar");
        if !self.confirm_reset {
            if ui
                .button("Restaurar todas as configurações ao padrão…")
                .clicked()
            {
                self.confirm_reset = true;
            }
        } else {
            ui.label(RichText::new("Isto apaga todos os perfis e volta tudo ao padrão (a inicialização com o Windows é mantida).").color(warn(ui)));
            ui.horizontal(|ui| {
                if ui.button("Sim, restaurar").clicked() {
                    self.confirm_reset = false;
                    self.reset_everything();
                }
                if ui.button("Cancelar").clicked() {
                    self.confirm_reset = false;
                }
            });
        }
    }

    // ───────────── Sobre ─────────────

    pub fn page_about(&mut self, ui: &mut Ui) {
        title(ui, "Sobre", "");
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), egui::vec2(72.0, 72.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("Caxi").strong().size(26.0));
                ui.label(format!("Versão {}", env!("CARGO_PKG_VERSION")));
                ui.label(RichText::new("Navegação universal pelo teclado para o Windows.").weak());
            });
        });
        ui.add_space(10.0);
        ui.label("Mostra etiquetas curtas sobre botões, links, abas e menus de qualquer programa (inclusive a barra de tarefas) e permite rolar páginas — tudo sem o mouse.");
        hint(ui, "Não coleta dados, não usa a rede e não precisa de privilégios de administrador. Licença MIT.");
        section(ui, "Atalhos padrão");
        let g = &self.saved.global;
        for (what, k) in [
            ("Mostrar etiquetas", g.hint_hotkey.to_string()),
            (
                "Etiquetas da barra de tarefas",
                g.taskbar_hotkey.to_string(),
            ),
            ("Modo de rolagem", g.scroll_toggle_hotkey.to_string()),
        ] {
            ui.label(format!("{what}: {k}"));
        }
    }

    // ───────────── Perfis ─────────────

    pub fn page_profiles(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        title(ui, "Perfis", "Configurações diferentes por aplicativo ou site. O perfil do site vence o do aplicativo, que vence o global; cada perfil só altera o que você personalizar.");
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
                ui.set_width(210.0);
                let sel = self.selected_profile;
                if ui
                    .selectable_label(sel.is_none(), RichText::new("Perfil global").strong())
                    .clicked()
                {
                    self.selected_profile = None;
                    self.sx.stop();
                }
                for (i, p) in self.draft.profiles.iter().enumerate() {
                    let kind = if p.is_site() { "site" } else { "app" };
                    let mut t = RichText::new(format!("{}  ·  {kind}", p.name));
                    if !p.active {
                        t = t.weak().strikethrough();
                    }
                    if ui.selectable_label(sel == Some(i), t).clicked() {
                        self.selected_profile = Some(i);
                        self.sx.stop();
                    }
                }
                if self.draft.profiles.is_empty() {
                    hint(ui, "Nenhum perfil ainda. Use “Novo”.");
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_min_width(440.0);
                match self
                    .selected_profile
                    .filter(|i| *i < self.draft.profiles.len())
                {
                    None => self.global_profile_panel(ui),
                    Some(i) => self.profile_editor(ui, i),
                }
            });
        });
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
            ui.menu_button("Novo ▾", |ui| {
                if ui.button("Perfil de aplicativo").clicked() {
                    self.add_profile(Profile::default());
                    ui.close();
                }
                if ui.button("Perfil de site").clicked() {
                    self.add_profile(Profile::new_site("Novo site", ""));
                    ui.close();
                }
                ui.separator();
                ui.label(RichText::new("A partir de um modelo").small().weak());
                for t in templates() {
                    if ui.button(&t.name).clicked() {
                        self.add_profile(t);
                        ui.close();
                    }
                }
            });
            let sel = self
                .selected_profile
                .filter(|i| *i < self.draft.profiles.len());
            if ui
                .add_enabled(sel.is_some(), egui::Button::new("Duplicar"))
                .clicked()
            {
                if let Some(i) = sel {
                    let d = self.draft.profiles[i].duplicate();
                    self.add_profile(d);
                }
            }
            if ui
                .add_enabled(sel.is_some(), egui::Button::new("Excluir"))
                .clicked()
            {
                self.confirm_delete = sel;
            }
            ui.menu_button("Exportar ▾", |ui| {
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
        self.profile_message = None;
    }

    /// "Criar perfil para o programa/site que você estava usando".
    fn context_shortcuts(&mut self, ui: &mut Ui) {
        let Some(c) = self.context.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            let can_create_app =
                !c.app.is_empty() && c.app_profile.is_none() && c.app != "caxi.exe";
            if can_create_app
                && ui
                    .small_button(format!("Criar perfil para {}", c.app))
                    .clicked()
            {
                let name = c.app.trim_end_matches(".exe").to_string();
                self.add_profile(Profile::new_app(&name, &c.app));
            }
            if let Some(site) = &c.site {
                if c.site_profile.is_none()
                    && ui
                        .small_button(format!("Criar perfil para {site}"))
                        .clicked()
                {
                    self.add_profile(Profile::new_site(site, site));
                }
            }
        });
    }

    fn profile_editor(&mut self, ui: &mut Ui, i: usize) {
        let base = self.draft.global.clone();
        let p = &mut self.draft.profiles[i];
        let is_site = p.is_site();
        ui.horizontal(|ui| {
            ui.label("Nome");
            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(220.0));
            ui.checkbox(&mut p.active, "Perfil ativo");
        });

        ui.add_space(4.0);
        match &mut p.matcher {
            Matcher::App(a) => {
                ui.label(RichText::new("Identificação do aplicativo").strong());
                ui.horizontal(|ui| {
                    ui.label("Executável");
                    ui.add(
                        egui::TextEdit::singleline(&mut a.exe)
                            .hint_text("chrome.exe")
                            .desired_width(200.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Título contém (opcional)");
                    ui.add(egui::TextEdit::singleline(&mut a.title_contains).desired_width(200.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Classe da janela (opcional)");
                    ui.add(egui::TextEdit::singleline(&mut a.class_name).desired_width(200.0));
                });
            }
            Matcher::Site(s) => {
                ui.label(RichText::new("Identificação do site").strong());
                ui.horizontal(|ui| {
                    ui.label("Endereço");
                    ui.add(
                        egui::TextEdit::singleline(&mut s.host)
                            .hint_text("youtube.com")
                            .desired_width(200.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Caminho (opcional)");
                    ui.add(
                        egui::TextEdit::singleline(&mut s.path_prefix)
                            .hint_text("/r/rust")
                            .desired_width(200.0),
                    );
                });
                hint(ui, "O site é lido da barra de endereços do navegador (Chrome, Edge, Firefox, Brave, Opera, Vivaldi…), não do título da janela. Cobre também os subdomínios.");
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
            .id_salt(("pa", i))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                appearance_form(ui, &mut f, &mut self.preview_request);
            });
        egui::CollapsingHeader::new("Letras")
            .id_salt(("pl", i))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                alphabet_form(ui, &mut f);
            });
        egui::CollapsingHeader::new("Atalhos")
            .id_salt(("ps", i))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                shortcuts_form(ui, &mut self.sx, &mut f, !is_site);
            });
        egui::CollapsingHeader::new("Rolagem")
            .id_salt(("pr", i))
            .show(ui, |ui| {
                let mut f = Form::Ov {
                    o: &mut p.overrides,
                    base: &base,
                };
                scroll_form(ui, &mut f);
            });
    }
}
