//! The pages of the settings window.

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
                ui.label(RichText::new("•").color(color).size(22.0));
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
        ui.checkbox(&mut self.draft.taskbar_follow_up, "Etiquetar automaticamente o menu aberto (ícones ocultos, configurações rápidas, pesquisa…)");
        hint(ui, "O atalho exclusivo da barra de tarefas (Atalhos) funciona com qualquer programa em primeiro plano e mostra o botão Iniciar, a pesquisa, apps fixados e abertos, ícones da bandeja, relógio, configurações rápidas, notificações e Visão de tarefas.");
        hint(ui, "O Caxi não etiqueta o Menu Iniciar: depois de abri-lo (inclusive pelo botão Iniciar etiquetado), use a navegação nativa do Windows pelo teclado.");
        hint(ui, "Barra com ocultação automática: o Caxi a revela com Win+T e devolve o foco ao cancelar. Há uma barra por monitor quando o Windows está configurado assim; todas são etiquetadas.");
        hint(ui, "Dica: mantenha Shift pressionado ao completar uma etiqueta para clicar com o botão direito (por exemplo, no menu de contexto de um ícone da bandeja).");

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
                // Absolute path so a stray explorer.exe next to Caxi or in the
                // current directory can never be picked up instead.
                let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
                let explorer = std::path::Path::new(&windir).join("explorer.exe");
                let _ = std::process::Command::new(explorer).arg(dir).spawn();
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
}
