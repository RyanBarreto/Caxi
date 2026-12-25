//! The "+ Adicionar perfil" dialogs: choose Aplicativo or Site, then the
//! application picker or the site form. They only build a profile; editing and
//! saving stay with the profiles page.

use std::sync::mpsc::{self, Receiver};
use std::thread;

use caxi_core::apps::visible;
use caxi_core::i18n::{language, tr, tr_args};
use caxi_core::profile::{same_target, templates};
use caxi_core::{
    parse_site_input, AppEntry, AppFilter, AppSort, Matcher, Message, Profile, SiteMatch,
};
use caxi_windows::Command;
use eframe::egui::{self, Key, Modifiers, RichText, Ui};

use super::icons::Icons;
use super::theme::{err, warn};
use super::widgets::{entry, hint};

const WIDTH: f32 = 520.0;
const ROW: f32 = 40.0;

pub struct Picker {
    /// `Some(i)`: change the program of profile `i` instead of creating one.
    pub target: Option<usize>,
    loading: Option<Receiver<Vec<AppEntry>>>,
    apps: Vec<AppEntry>,
    query: String,
    filter: AppFilter,
    sort: AppSort,
    selected: Option<String>,
    focus_search: bool,
    scroll_to_selected: bool,
}

impl Picker {
    pub fn new(ctx: &egui::Context, target: Option<usize>) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        // Enumerated only now, when the list is wanted, and off the UI thread.
        thread::spawn(move || {
            let _ = tx.send(caxi_windows::apps::list());
            ctx.request_repaint();
        });
        Self {
            target,
            loading: Some(rx),
            apps: Vec::new(),
            query: String::new(),
            filter: AppFilter::All,
            sort: AppSort::Relevance,
            selected: None,
            focus_search: true,
            scroll_to_selected: false,
        }
    }
}

#[derive(Default)]
pub struct SiteForm {
    name: String,
    url: String,
    only_path: bool,
    exact_host: bool,
    /// "Usar site atual" was pressed and the answer is awaited.
    waiting: bool,
    error: Option<Message>,
    focus: bool,
}

impl SiteForm {
    pub fn new() -> Self {
        Self {
            focus: true,
            ..Default::default()
        }
    }

    /// The matcher described by the form, or why it cannot be built.
    fn matcher(&self) -> Result<SiteMatch, Message> {
        let (host, path) = parse_site_input(&self.url).map_err(|e| e.message())?;
        if self.only_path && path.is_empty() {
            return Err(Message::new("site.path_required"));
        }
        Ok(SiteMatch {
            host,
            path_prefix: if self.only_path { path } else { String::new() },
            exact_host: self.exact_host,
        })
    }

    fn set_url(&mut self, url: String) {
        self.only_path = parse_site_input(&url).is_ok_and(|(_, p)| !p.is_empty());
        self.url = url;
    }
}

pub enum Wizard {
    Kind,
    App(Box<Picker>),
    Site(SiteForm),
}

pub enum Outcome {
    Open,
    Close,
    /// A finished new profile.
    Create(Box<Profile>),
    /// A new program for an existing profile.
    Replace(usize, AppEntry),
    /// "Procurar…": show the system file dialog.
    Browse,
}

pub struct Env<'a> {
    pub icons: &'a mut Icons,
    pub profiles: &'a [Profile],
    pub recent: &'a [String],
    pub current_site: &'a mut Option<Result<String, Message>>,
    pub cmds: &'a mut Vec<Command>,
}

/// A profile for a chosen program.
pub fn profile_for(app: &AppEntry) -> Profile {
    let mut p = Profile::new_app(&app.name, &app.exe);
    if let Matcher::App(a) = &mut p.matcher {
        a.path = app.path.clone();
    }
    p
}

fn header(ui: &mut Ui, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().size(18.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = ui
                .button("×")
                .on_hover_text(tr("wizard.close_tooltip"))
                .clicked();
        });
    });
    ui.add_space(6.0);
    close
}

fn clash(profiles: &[Profile], matcher: &Matcher) -> Option<String> {
    profiles
        .iter()
        .find(|p| p.active && same_target(&p.matcher, matcher))
        .map(|p| tr_args("wizard.clash", &[("name", &p.name)]))
}

pub fn show(ctx: &egui::Context, wizard: &mut Wizard, env: &mut Env) -> Outcome {
    egui::Modal::new(egui::Id::unique("caxi-add-profile"))
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            let outcome = match wizard {
                Wizard::Kind => kind(ui, wizard, env),
                Wizard::App(p) => picker(ui, p, env),
                Wizard::Site(f) => site(ui, f, env),
            };
            if escape {
                Outcome::Close
            } else {
                outcome
            }
        })
        .inner
}

fn kind(ui: &mut Ui, wizard: &mut Wizard, env: &Env) -> Outcome {
    let mut out = Outcome::Open;
    if header(ui, tr("wizard.add_profile")) {
        out = Outcome::Close;
    }
    let size = egui::vec2((WIDTH - 10.0) / 2.0, 76.0);
    ui.horizontal(|ui| {
        let app = egui::Button::new(tr("wizard.app_button")).min_size(size);
        let r = ui.add(app);
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        if r.clicked() {
            *wizard = Wizard::App(Box::new(Picker::new(ui.ctx(), None)));
        }
        let site = egui::Button::new(tr("wizard.site_button")).min_size(size);
        if ui.add(site).clicked() {
            *wizard = Wizard::Site(SiteForm::new());
        }
    });
    ui.add_space(8.0);
    ui.label(RichText::new(tr("wizard.templates")).small().weak());
    ui.horizontal_wrapped(|ui| {
        for t in templates(language()) {
            let taken = env
                .profiles
                .iter()
                .any(|p| same_target(&p.matcher, &t.matcher));
            if ui
                .add_enabled(!taken, egui::Button::new(&t.name))
                .on_disabled_hover_text(tr("wizard.taken"))
                .clicked()
            {
                out = Outcome::Create(Box::new(t));
            }
        }
    });
    out
}

fn picker(ui: &mut Ui, p: &mut Picker, env: &mut Env) -> Outcome {
    let mut out = Outcome::Open;
    if header(ui, tr("wizard.add_app")) {
        out = Outcome::Close;
    }
    if let Some(rx) = &p.loading {
        match rx.try_recv() {
            Ok(apps) => {
                p.apps = apps;
                p.loading = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => p.loading = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    // Arrows move the selection even while the search box has the focus.
    let step = ui.input_mut(|i| {
        let down = i.consume_key(Modifiers::NONE, Key::ArrowDown);
        let up = i.consume_key(Modifiers::NONE, Key::ArrowUp);
        i32::from(down) - i32::from(up)
    });

    let search = ui.add(
        egui::TextEdit::singleline(&mut p.query)
            .hint_text(tr("wizard.search_apps"))
            .desired_width(f32::INFINITY),
    );
    // Asked again until granted: the dialog's first frame is only measured.
    if p.focus_search {
        search.request_focus();
        p.focus_search = !search.has_focus();
    }
    let entered = search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if entered {
        p.focus_search = true; // stays put if there is nothing to confirm
    }

    ui.horizontal_wrapped(|ui| {
        for (f, name) in [
            (AppFilter::All, "wizard.filter_all"),
            (AppFilter::Running, "wizard.filter_running"),
            (AppFilter::Installed, "wizard.filter_installed"),
            (AppFilter::Recent, "wizard.filter_recent"),
        ] {
            ui.selectable_value(&mut p.filter, f, tr(name));
        }
        ui.separator();
        for (s, name) in [
            (AppSort::Relevance, "wizard.sort_open"),
            (AppSort::NameAsc, "wizard.sort_az"),
            (AppSort::NameDesc, "wizard.sort_za"),
        ] {
            ui.selectable_value(&mut p.sort, s, tr(name));
        }
    });
    if p.filter == AppFilter::Recent {
        hint(ui, tr("wizard.recent_hint"));
    }
    ui.separator();

    let shown = visible(&p.apps, &p.query, p.filter, p.sort, env.recent);
    // Typing selects the best match, so Enter confirms it straight away.
    if search.changed() {
        p.selected = shown.first().map(|&i| p.apps[i].exe.clone());
        p.scroll_to_selected = true;
    }
    let mut position = shown
        .iter()
        .position(|&i| Some(&p.apps[i].exe) == p.selected.as_ref());
    if step != 0 && !shown.is_empty() {
        let next = match position {
            Some(at) => (at as i32 + step).clamp(0, shown.len() as i32 - 1) as usize,
            None => 0,
        };
        position = Some(next);
        p.selected = Some(p.apps[shown[next]].exe.clone());
        p.scroll_to_selected = true;
    }
    // A selection hidden by the search cannot be confirmed by accident.
    let valid = position.map(|at| shown[at]);

    let height = (ui.ctx().content_rect().height() - 300.0).clamp(120.0, 340.0);
    let mut confirm = entered && valid.is_some();
    let mut area = egui::ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false]);
    if std::mem::take(&mut p.scroll_to_selected) {
        if let Some(at) = position {
            let full = ROW + ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset((at as f32 * full - height / 2.0).max(0.0));
        }
    }
    if p.loading.is_some() {
        ui.spinner();
        hint(ui, tr("wizard.searching"));
    } else if shown.is_empty() {
        hint(ui, tr("wizard.nothing_found"));
    }
    area.show_rows(ui, ROW, shown.len(), |ui, rows| {
        for &i in &shown[rows] {
            let app = &p.apps[i];
            let chosen = p.selected.as_deref() == Some(app.exe.as_str());
            ui.horizontal(|ui| {
                ui.set_height(ROW);
                env.icons.show(ui, &app.path, &app.name);
                let detail = if app.running {
                    tr_args("wizard.running_suffix", &[("exe", &app.exe)])
                } else {
                    app.exe.clone()
                };
                let r = entry(ui, chosen, &app.name, &detail, false);
                let r = if app.path.is_empty() {
                    r
                } else {
                    r.on_hover_text(&app.path)
                };
                if r.clicked() {
                    // Enter on the already selected, focused row confirms it.
                    if chosen && ui.input(|i| i.key_pressed(Key::Enter)) {
                        confirm = true;
                    }
                    p.selected = Some(app.exe.clone());
                }
                if r.double_clicked() {
                    confirm = true;
                }
            });
        }
    });

    ui.separator();
    ui.horizontal(|ui| {
        if ui.button(tr("wizard.browse")).clicked() {
            out = Outcome::Browse;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("common.cancel")).clicked() {
                out = Outcome::Close;
            }
            let add = egui::Button::new(tr("wizard.add_selected"));
            if ui.add_enabled(valid.is_some(), add).clicked() {
                confirm = true;
            }
        });
    });

    if confirm {
        // `p.selected` may have changed by a click in this very frame.
        let app = p.apps.iter().find(|a| Some(&a.exe) == p.selected.as_ref());
        if let Some(app) = app {
            out = match p.target {
                Some(i) => Outcome::Replace(i, app.clone()),
                None => Outcome::Create(Box::new(profile_for(app))),
            };
        }
    }
    out
}

fn site(ui: &mut Ui, f: &mut SiteForm, env: &mut Env) -> Outcome {
    let mut out = Outcome::Open;
    if header(ui, tr("wizard.add_site")) {
        out = Outcome::Close;
    }
    if f.waiting {
        if let Some(answer) = env.current_site.take() {
            f.waiting = false;
            match answer {
                Ok(url) => {
                    f.set_url(url);
                    f.error = None;
                }
                Err(e) => f.error = Some(e),
            }
        }
    }

    ui.label(tr("wizard.profile_name"));
    let name = ui.add(
        egui::TextEdit::singleline(&mut f.name)
            .hint_text("YouTube")
            .desired_width(f32::INFINITY),
    );
    if f.focus {
        name.request_focus();
        f.focus = !name.has_focus();
    }
    ui.label(tr("wizard.site_address"));
    let url = ui.add(
        egui::TextEdit::singleline(&mut f.url)
            .hint_text(tr("wizard.address_hint"))
            .desired_width(f32::INFINITY),
    );
    if url.changed() {
        f.error = None;
        let typed = f.url.clone();
        f.set_url(typed);
    }
    let entered =
        (url.lost_focus() || name.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
    if ui
        .add_enabled(!f.waiting, egui::Button::new(tr("wizard.use_current")))
        .on_hover_text(tr("wizard.use_current_tooltip"))
        .clicked()
    {
        *env.current_site = None;
        env.cmds.push(Command::ReadCurrentSite);
        f.waiting = true;
    }

    ui.add_space(6.0);
    ui.label(RichText::new(tr("wizard.where")).strong());
    ui.radio_value(&mut f.only_path, false, tr("wizard.whole_site"));
    ui.radio_value(&mut f.only_path, true, tr("wizard.path_only"));
    let mut subdomains = !f.exact_host;
    ui.checkbox(&mut subdomains, tr("wizard.subdomains"));
    f.exact_host = !subdomains;

    let built = f.matcher();
    ui.add_space(4.0);
    match &built {
        Ok(m) => {
            let key = if m.exact_host {
                "wizard.applies_to"
            } else {
                "wizard.applies_to_sub"
            };
            let target = format!("{}{}", m.host, m.path_prefix);
            hint(ui, &tr_args(key, &[("target", &target)]));
            if let Some(w) = clash(env.profiles, &Matcher::Site(m.clone())) {
                ui.label(RichText::new(w).small().color(warn(ui)));
            }
        }
        Err(e) if !f.url.trim().is_empty() => {
            ui.label(RichText::new(e.text()).small().color(err(ui)));
        }
        Err(_) => {}
    }
    if let Some(e) = &f.error {
        ui.label(RichText::new(e.text()).small().color(err(ui)));
    }

    ui.separator();
    let mut confirm = entered;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button(tr("common.cancel")).clicked() {
            out = Outcome::Close;
        }
        let create = egui::Button::new(tr("wizard.create"));
        if ui.add_enabled(built.is_ok(), create).clicked() {
            confirm = true;
        }
    });
    if let (true, Ok(m)) = (confirm, built) {
        let name = match f.name.trim() {
            "" => m.host.clone(),
            n => n.to_string(),
        };
        let mut p = Profile::new_site(&name, &m.host);
        p.matcher = Matcher::Site(m);
        out = Outcome::Create(Box::new(p));
    }
    out
}
