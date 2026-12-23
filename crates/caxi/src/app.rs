//! The settings window. It owns no Windows logic: it edits a draft of the
//! configuration, sends [`Command`]s to the engine thread and reacts to
//! [`Event`]s, so it can never block the hotkeys.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use caxi_core::{Appearance, Config, Hotkey};
use caxi_windows::{
    autostart, spawn, Command, ContextInfo, EngineHandle, Event, HotkeyKind, TrayIconImage,
    UiBridge,
};
use eframe::egui::{self, Color32, RichText, ViewportCommand};

use crate::settings::ConfigStore;
use crate::ui::icons::Icons;
use crate::ui::theme::{self, err, ok, warn};
use crate::ui::widgets::Sx;
use crate::ui::wizard::Wizard;
use crate::{branding, text, validate};

/// Also used by a second instance to find and raise this window.
pub const WINDOW_TITLE: &str = "Caxi";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Shortcuts,
    Scroll,
    Profiles,
    Windows,
    Advanced,
    About,
}

impl Page {
    const ALL: [(Page, &'static str); 8] = [
        (Page::General, "Geral"),
        (Page::Appearance, "Aparência"),
        (Page::Shortcuts, "Atalhos"),
        (Page::Scroll, "Rolagem"),
        (Page::Profiles, "Perfis"),
        (Page::Windows, "Integração com Windows"),
        (Page::Advanced, "Avançado"),
        (Page::About, "Sobre"),
    ];
}

/// Result of a file dialog that ran on its own thread.
pub enum DialogOutcome {
    /// Text of the chosen file, or a message if it could not be read.
    Imported(Result<String, String>),
    Exported(Result<PathBuf, String>),
    /// Program chosen with "Procurar…" in the application picker.
    Program(Result<caxi_core::AppEntry, String>),
    Cancelled,
}

pub struct CaxiApp {
    pub store: Arc<ConfigStore>,
    engine: Option<EngineHandle>,
    pub logo: egui::TextureHandle,

    /// Last configuration applied (what the engine and the file have).
    pub saved: Config,
    /// What the user is editing; differs from `saved` until "Aplicar".
    pub draft: Config,
    pub page: Page,
    /// Selected entry of the profiles page (`None` = global profile).
    pub selected_profile: Option<usize>,
    pub confirm_delete: Option<usize>,
    pub confirm_reset: bool,
    pub profile_search: String,
    pub wizard: Option<Wizard>,
    pub icons: Icons,
    /// Answer to "Usar site atual".
    pub current_site: Option<Result<String, String>>,
    pub sx: Sx,
    pub preview_request: Option<Appearance>,

    pub enabled: bool,
    pub active_hotkeys: [Option<Hotkey>; 3],
    pub hotkey_problems: [Option<String>; 3],
    pub tray_available: bool,
    pub last_result: Option<(bool, String)>,
    pub context: Option<ContextInfo>,
    pub scroll_active: bool,

    pub notices: Vec<String>,
    pub save_error: Option<String>,
    pub autostart_error: Option<String>,
    pub profile_message: Option<(bool, String)>,
    pub dialog: Option<Receiver<DialogOutcome>>,

    window_hidden: bool,
    quitting: bool,
}

fn tray_image(active: bool) -> TrayIconImage {
    TrayIconImage {
        rgba: branding::tray_rgba(active),
        width: 32,
        height: 32,
    }
}

impl CaxiApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        store: Arc<ConfigStore>,
        notices: Vec<String>,
    ) -> Result<Self, String> {
        let cfg = store.get();
        theme::apply(&cc.egui_ctx, cfg.theme);

        // Keep the registry entry pointing at the current exe (it may have been
        // moved), and retire the entry the old Clickless name left behind.
        if cfg.start_with_windows {
            if !autostart::is_enabled_for_current_exe() || autostart::legacy_entry_exists() {
                if let Err(e) = autostart::set_enabled(true) {
                    log::warn!("could not refresh autostart entry: {e}");
                }
            }
        } else if autostart::legacy_entry_exists() {
            autostart::remove_legacy_entry();
        }

        let ctx = cc.egui_ctx.clone();
        let persist = store.clone();
        let bridge = UiBridge {
            notify: Arc::new(move || ctx.request_repaint()),
            on_enabled_changed: Arc::new(move |enabled| {
                if let Err(e) = persist.update(|c| c.enabled = enabled) {
                    log::warn!("could not save 'enabled': {e}");
                }
            }),
            tray_on: tray_image(true),
            tray_off: tray_image(false),
        };
        let engine = spawn(cfg.clone(), bridge)?;

        let logo = cc.egui_ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &branding::icon_rgba(64)),
            egui::TextureOptions::LINEAR,
        );

        Ok(Self {
            store,
            engine: Some(engine),
            logo,
            saved: cfg.clone(),
            draft: cfg.clone(),
            page: Page::General,
            selected_profile: None,
            confirm_delete: None,
            confirm_reset: false,
            profile_search: String::new(),
            wizard: None,
            icons: Icons::default(),
            current_site: None,
            sx: Sx::default(),
            preview_request: None,
            enabled: cfg.enabled,
            active_hotkeys: [None; 3],
            hotkey_problems: [None, None, None],
            tray_available: false,
            last_result: None,
            context: None,
            scroll_active: false,
            notices,
            save_error: None,
            autostart_error: None,
            profile_message: None,
            dialog: None,
            window_hidden: false,
            quitting: false,
        })
    }

    pub fn send(&self, cmd: Command) {
        if let Some(e) = &self.engine {
            e.send(cmd);
        }
    }

    // ───────── draft / apply ─────────

    pub fn is_dirty(&self) -> bool {
        self.draft != self.saved
    }

    pub fn problems(&self) -> Vec<String> {
        validate::problems(&self.draft)
    }

    /// Saves the draft and hands it to the engine. Refuses invalid drafts.
    pub fn apply(&mut self) {
        if !self.problems().is_empty() {
            return;
        }
        let new = self.draft.clone();
        self.save_error = self
            .store
            .update(|c| {
                let enabled = c.enabled;
                *c = new.clone();
                c.enabled = enabled;
            })
            .err()
            .map(|e| format!("Não foi possível salvar as configurações: {e}"));
        self.saved = self.store.get();
        self.draft = self.saved.clone();
        self.send(Command::ApplyConfig(Box::new(self.saved.clone())));
    }

    pub fn discard(&mut self) {
        self.draft = self.saved.clone();
        if let Some(i) = self.selected_profile {
            if i >= self.draft.profiles.len() {
                self.selected_profile = None;
            }
        }
        self.sx.stop();
    }

    /// Writes a change that takes effect at once (not through the apply bar)
    /// into the saved config and the draft alike.
    pub fn save_now(&mut self, change: impl Fn(&mut Config)) {
        change(&mut self.saved);
        change(&mut self.draft);
        self.save_error = self
            .store
            .update(|c| change(c))
            .err()
            .map(|e| format!("Não foi possível salvar as configurações: {e}"));
    }

    /// Switches the interface theme at once and remembers the choice.
    pub fn set_theme(&mut self, ctx: &egui::Context, mode: caxi_core::ThemeMode) {
        theme::apply(ctx, mode);
        self.save_now(|c| c.theme = mode);
    }

    pub fn set_autostart(&mut self, on: bool) {
        match autostart::set_enabled(on) {
            Ok(()) => {
                self.autostart_error = None;
                self.save_now(|c| c.start_with_windows = on);
            }
            Err(e) => {
                self.autostart_error = Some(format!(
                    "Não foi possível {} a inicialização automática: {e}",
                    if on { "ativar" } else { "desativar" }
                ));
            }
        }
    }

    pub fn reset_everything(&mut self) {
        let keep_autostart = self.saved.start_with_windows;
        self.draft = Config {
            start_with_windows: keep_autostart,
            enabled: self.enabled,
            ..Config::default()
        };
        self.selected_profile = None;
        self.apply();
    }

    // ───────── window ─────────

    fn show_window(&mut self, ctx: &egui::Context) {
        self.window_hidden = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        if self.tray_available {
            self.window_hidden = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        } else {
            // Without a tray icon there would be no way back, so only minimise.
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    // ───────── engine events ─────────

    fn revert_hotkey(&mut self, kind: HotkeyKind, to: Hotkey) {
        let set = move |c: &mut Config| match kind {
            HotkeyKind::Hint => c.global.hint_hotkey = to,
            HotkeyKind::Taskbar => c.global.taskbar_hotkey = to,
            HotkeyKind::ScrollToggle => c.global.scroll_toggle_hotkey = to,
        };
        self.save_now(set);
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Some(ev) = self.engine.as_ref().and_then(|e| e.try_recv()) {
            match ev {
                Event::HotkeyRegistered { kind, hotkey } => {
                    self.active_hotkeys[kind as usize] = Some(hotkey);
                    self.hotkey_problems[kind as usize] = None;
                }
                Event::HotkeyFailed {
                    kind,
                    attempted,
                    in_use,
                    reason,
                    active,
                } => {
                    self.active_hotkeys[kind as usize] = active;
                    self.hotkey_problems[kind as usize] = Some(if in_use {
                        text::hotkey_in_use(&attempted)
                    } else if reason.contains("outra função") {
                        format!("O atalho {attempted} já é usado por outra função do Caxi.")
                    } else {
                        text::hotkey_failed(&attempted, &reason)
                    });
                    if let Some(prev) = active {
                        self.revert_hotkey(kind, prev);
                    }
                    // The user must see this, even if the app started in the tray.
                    self.show_window(ctx);
                }
                Event::EnabledChanged(b) => {
                    self.enabled = b;
                    self.saved.enabled = b;
                    self.draft.enabled = b;
                }
                Event::TrayAvailable(ok) => {
                    self.tray_available = ok;
                    if !ok {
                        self.show_window(ctx);
                    }
                }
                Event::OpenSettings => self.show_window(ctx),
                Event::QuitRequested => self.quit(ctx),
                Event::Activated { name, method } => {
                    self.last_result = Some((true, format!("\"{name}\" acionado ({method})")));
                }
                Event::ActivationFailed { name, reason } => {
                    self.last_result = Some((
                        false,
                        format!("Não foi possível acionar \"{name}\": {reason}"),
                    ));
                }
                Event::NothingFound => {
                    self.last_result = Some((false, "Nenhum elemento clicável encontrado.".into()));
                }
                Event::ScanFailed(why) => {
                    self.last_result =
                        Some((false, format!("Não foi possível ler a janela: {why}")));
                }
                Event::DisabledHere(who) => {
                    self.last_result = Some((
                        false,
                        format!("O Caxi está desativado neste contexto (perfil “{who}”)."),
                    ));
                }
                Event::Context(info) => self.context = Some(info),
                Event::ScrollMode(on) => self.scroll_active = on,
                Event::CurrentSite(answer) => self.current_site = Some(answer),
            }
        }
    }

    fn poll_dialog(&mut self) {
        let Some(rx) = &self.dialog else { return };
        match rx.try_recv() {
            Ok(outcome) => {
                self.dialog = None;
                match outcome {
                    DialogOutcome::Cancelled => {}
                    DialogOutcome::Imported(Err(e)) => self.profile_message = Some((false, e)),
                    DialogOutcome::Exported(Err(e)) => self.profile_message = Some((false, e)),
                    DialogOutcome::Exported(Ok(p)) => {
                        self.profile_message =
                            Some((true, format!("Perfis exportados para {}", p.display())));
                    }
                    DialogOutcome::Imported(Ok(txt)) => self.import_text(&txt),
                    DialogOutcome::Program(Ok(app)) => self.program_chosen(app),
                    DialogOutcome::Program(Err(e)) => self.profile_message = Some((false, e)),
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => self.dialog = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn import_text(&mut self, txt: &str) {
        let names: Vec<String> = self.draft.profiles.iter().map(|p| p.name.clone()).collect();
        match caxi_core::profile::import_profiles(txt, &names) {
            Ok((profiles, notes)) => {
                let n = profiles.len();
                self.draft.profiles.extend(profiles);
                let extra = if notes.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", notes.join("; "))
                };
                self.profile_message = Some((
                    true,
                    format!(
                        "{n} perfil(is) importado(s){extra}. Clique em Aplicar para ativá-los."
                    ),
                ));
            }
            Err(e) => self.profile_message = Some((false, format!("Importação falhou: {e}"))),
        }
    }

    // ───────── chrome ─────────

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), egui::vec2(38.0, 38.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("Caxi").strong().size(20.0));
                let (txt, col) = if self.enabled {
                    ("Ativo", ok(ui))
                } else {
                    ("Desativado", Color32::GRAY)
                };
                ui.label(RichText::new(format!("• {txt}")).small().color(col));
            });
        });
        let active = self
            .context
            .as_ref()
            .map_or("Global", |c| c.active_profile());
        ui.add(
            egui::Label::new(
                RichText::new(format!("Perfil ativo: {active}"))
                    .small()
                    .weak(),
            )
            .truncate(),
        );
        ui.add_space(10.0);
        for (page, name) in Page::ALL {
            let label = RichText::new(name).size(14.5);
            if ui.selectable_label(self.page == page, label).clicked() {
                self.sx.stop();
                self.wizard = None;
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .small()
                    .weak(),
            );
        });
    }

    fn apply_bar(&mut self, ui: &mut egui::Ui) {
        let problems = self.problems();
        ui.add_space(6.0);
        if !problems.is_empty() {
            for p in &problems {
                ui.label(RichText::new(format!("⚠ {p}")).small().color(err(ui)));
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Há alterações não aplicadas.").color(warn(ui)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can = problems.is_empty() && self.is_dirty();
                if ui
                    .add_enabled(can, egui::Button::new(RichText::new("Aplicar").strong()))
                    .clicked()
                {
                    self.apply();
                }
                if ui.button("Descartar").clicked() {
                    self.discard();
                }
            });
        });
        ui.add_space(6.0);
    }

    pub fn create_dialog(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce() -> DialogOutcome + Send + 'static,
    ) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    pub fn hide_or_minimize(&mut self, ctx: &egui::Context) {
        self.hide_window(ctx);
    }

    pub fn quit_app(&mut self, ctx: &egui::Context) {
        self.quit(ctx);
    }
}

impl eframe::App for CaxiApp {
    /// Runs even while the window is hidden in the tray (when the engine calls
    /// `request_repaint`), which is how tray clicks can re-open the window.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);
        self.poll_dialog();
        // `close_requested` is stale while hidden, so only trust it when visible.
        if !self.window_hidden && !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_window(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut nav_frame = egui::Frame::side_top_panel(ui.style());
        if let Some(c) = theme::sidebar_fill(ui) {
            nav_frame = nav_frame.fill(c);
        }
        egui::Panel::left("nav")
            .exact_size(200.0)
            .resizable(false)
            .frame(nav_frame)
            .show(ui, |ui| self.nav(ui));

        let show_bar = self.is_dirty() || !self.problems().is_empty();
        if show_bar {
            egui::Panel::bottom("apply").show(ui, |ui| self.apply_bar(ui));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(720.0));
                    match self.page {
                        Page::General => self.page_general(ui),
                        Page::Appearance => self.page_appearance(ui),
                        Page::Shortcuts => self.page_shortcuts(ui),
                        Page::Scroll => self.page_scroll(ui),
                        Page::Profiles => self.page_profiles(ui, &ctx),
                        Page::Windows => self.page_windows(ui),
                        Page::Advanced => self.page_advanced(ui),
                        Page::About => self.page_about(ui),
                    }
                    if let Some(e) = &self.save_error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(e).color(err(ui)));
                    }
                });
        });

        // Forward what the pages asked for.
        for cmd in std::mem::take(&mut self.sx.cmds) {
            self.send(cmd);
        }
        if let Some(a) = self.preview_request.take() {
            self.send(Command::PreviewLabels(Box::new(a)));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Removes the tray icon and releases hotkeys and hooks before the process ends.
        if let Some(engine) = self.engine.take() {
            engine.shutdown();
        }
    }
}
