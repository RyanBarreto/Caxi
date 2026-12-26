//! Per-application and per-site profiles: matching, priority, inheritance and
//! import/export. Pure logic; the Windows backend supplies [`ProcessInfo`] and
//! [`SiteInfo`].

use crate::i18n::{translate, Language, Message};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::settings::{Overrides, Settings};

/// Executables treated as web browsers (the only ones whose address bar is read).
pub const BROWSER_EXES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "chromium.exe",
    "librewolf.exe",
    "zen.exe",
    "waterfox.exe",
    "arc.exe",
];

pub fn is_browser(exe: &str) -> bool {
    let e = normalize_exe(exe);
    BROWSER_EXES.contains(&e.as_str())
}

/// Lowercase file name that always ends in `.exe`.
pub fn normalize_exe(exe: &str) -> String {
    let name = exe
        .trim()
        .trim_matches('"')
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    if name.is_empty() || name.ends_with(".exe") {
        name
    } else {
        format!("{name}.exe")
    }
}

/// What the backend knows about the foreground window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessInfo {
    pub exe: String,
    pub title: String,
    pub class_name: String,
}

/// Normalised address of the page shown in a browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteInfo {
    pub host: String,
    /// Always starts with `/`; no query or fragment.
    pub path: String,
}

impl SiteInfo {
    /// Parses what a browser shows in its address bar: `https://a.b/c?d`,
    /// `a.b/c` (Chromium hides the scheme) or `www.a.b`. Text that is clearly
    /// not an address (spaces, other schemes) gives `None`.
    pub fn from_address(raw: &str) -> Option<SiteInfo> {
        let t = raw.trim();
        if t.is_empty() || t.contains(char::is_whitespace) {
            return None;
        }
        let rest = match t.split_once("://") {
            Some((scheme, r))
                if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
            {
                r
            }
            Some(_) => return None,
            None => t,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        let authority = authority.rsplit('@').next().unwrap_or("");
        let host = authority
            .rsplit_once(':')
            .filter(|(_, p)| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            .map_or(authority, |(h, _)| h);
        let host = normalize_host(host);
        if !valid_host(&host) {
            return None;
        }
        if !host
            .chars()
            .all(|c| c.is_alphanumeric() || c == '.' || c == '-' || c == '_')
        {
            return None;
        }
        let path_end = tail.find(['?', '#']).unwrap_or(tail.len());
        let mut path = tail[..path_end].to_string();
        if !path.starts_with('/') {
            path.insert(0, '/');
        }
        Some(SiteInfo { host, path })
    }
}

fn normalize_host(h: &str) -> String {
    let h = h.trim().trim_end_matches('.').to_lowercase();
    h.strip_prefix("www.").unwrap_or(&h).to_string()
}

/// `localhost`, or at least two non-empty labels that do not start or end with `-`.
fn valid_host(h: &str) -> bool {
    h == "localhost"
        || (h.len() <= 253
            && h.contains('.')
            && h.split('.').all(|l| {
                !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-')
            }))
}

/// Comparable form of a path: percent escapes decoded (except `/`), lower case,
/// no trailing slash. The site root is the empty string.
fn normalize_path(p: &str) -> String {
    let bytes = p.trim().as_bytes();
    let mut out = Vec::with_capacity(bytes.len() + 1);
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                let v = (a * 16 + b) as u8;
                if v != b'/' {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8_lossy(&out).to_lowercase();
    while s.ends_with('/') {
        s.pop();
    }
    if !s.is_empty() && !s.starts_with('/') {
        s.insert(0, '/');
    }
    s
}

/// Why a typed site address cannot be used in a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiteError {
    Empty,
    /// `chrome://`, `file://`, `ftp://`…
    NotWeb,
    Invalid,
}

impl SiteError {
    /// The explanation shown to the user.
    pub fn message(&self) -> Message {
        Message::new(match self {
            SiteError::Empty => "site.empty",
            SiteError::NotWeb => "site.not_web",
            SiteError::Invalid => "site.invalid",
        })
    }
}

/// Turns anything a person may type or paste (`youtube.com`,
/// `https://www.youtube.com/`, `*.github.com/a?utm=1`) into a normalised host
/// and path. The path is empty for the site root; query and fragment are dropped.
pub fn parse_site_input(input: &str) -> Result<(String, String), SiteError> {
    let t = input.trim();
    if t.is_empty() {
        return Err(SiteError::Empty);
    }
    if let Some((scheme, _)) = t.split_once("://") {
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return Err(SiteError::NotWeb);
        }
    }
    let t = t.replacen("://*.", "://", 1);
    let t = t.strip_prefix("*.").unwrap_or(&t);
    let site = SiteInfo::from_address(t).ok_or(SiteError::Invalid)?;
    Ok((site.host, normalize_path(&site.path)))
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppMatch {
    /// Executable file name, e.g. `chrome.exe` (case-insensitive, `.exe` optional).
    pub exe: String,
    /// Optional: the window title must contain this text.
    pub title_contains: String,
    /// Optional: exact window class name.
    pub class_name: String,
    /// Full path of the program when it was picked from the list. Used only to
    /// show its icon, never for matching, and left out of exported files.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteMatch {
    /// `youtube.com` matches the domain and its subdomains; `*.` prefix is accepted.
    pub host: String,
    /// Optional path such as `/r/rust`: that page and everything below it.
    pub path_prefix: String,
    /// `true` excludes subdomains. Absent in 2.0.4 files, which included them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub exact_host: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Matcher {
    App(AppMatch),
    Site(SiteMatch),
}

impl AppMatch {
    /// `None` = no match; otherwise a specificity score (higher wins).
    pub fn score(&self, p: &ProcessInfo) -> Option<u32> {
        let exe = normalize_exe(&self.exe);
        if exe.is_empty() || exe != normalize_exe(&p.exe) {
            return None;
        }
        let mut s = 1;
        if !self.title_contains.trim().is_empty() {
            if !p
                .title
                .to_lowercase()
                .contains(&self.title_contains.trim().to_lowercase())
            {
                return None;
            }
            s += 1;
        }
        if !self.class_name.trim().is_empty() {
            if !p.class_name.eq_ignore_ascii_case(self.class_name.trim()) {
                return None;
            }
            s += 1;
        }
        Some(s)
    }
}

impl SiteMatch {
    /// Host and path as used for comparisons. The host field may hold a whole
    /// address (2.0.4 let people paste one); its path counts when no separate
    /// path was given.
    pub fn normalized(&self) -> Option<(String, String)> {
        let (host, host_path) = parse_site_input(&self.host).ok()?;
        let own = normalize_path(self.path_prefix.split(['?', '#']).next().unwrap_or(""));
        Some((host, if own.is_empty() { host_path } else { own }))
    }

    /// `None` = no match; otherwise a specificity score (higher wins). Any
    /// profile with a path beats any profile for a whole domain.
    pub fn score(&self, site: &SiteInfo) -> Option<u32> {
        let (host, path) = self.normalized()?;
        let exact = site.host == host;
        let sub = !self.exact_host
            && site.host.len() > host.len()
            && site.host.ends_with(&host)
            && site.host.as_bytes()[site.host.len() - host.len() - 1] == b'.';
        if !exact && !sub {
            return None;
        }
        if !path.is_empty() {
            let page = normalize_path(&site.path);
            let below = page
                .strip_prefix(&path)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
            if !below {
                return None;
            }
        }
        let labels = host.split('.').count() as u32;
        Some(1 + path.len().min(100_000) as u32 * 10_000 + labels * 10 + u32::from(self.exact_host))
    }
}

/// Another enabled profile aimed at the same target as `profiles[index]`. Only
/// one of the two can ever win, so the interface warns about it.
pub fn conflicts(profiles: &[Profile], index: usize) -> Vec<usize> {
    let Some(me) = profiles.get(index) else {
        return Vec::new();
    };
    if !me.active || !me.matcher_is_complete() {
        return Vec::new();
    }
    profiles
        .iter()
        .enumerate()
        .filter(|(i, p)| *i != index && p.active && same_target(&me.matcher, &p.matcher))
        .map(|(i, _)| i)
        .collect()
}

pub fn same_target(a: &Matcher, b: &Matcher) -> bool {
    match (a, b) {
        (Matcher::App(a), Matcher::App(b)) => {
            let exe = normalize_exe(&a.exe);
            !exe.is_empty()
                && exe == normalize_exe(&b.exe)
                && a.title_contains.trim().to_lowercase() == b.title_contains.trim().to_lowercase()
                && a.class_name
                    .trim()
                    .eq_ignore_ascii_case(b.class_name.trim())
        }
        (Matcher::Site(a), Matcher::Site(b)) => {
            a.exact_host == b.exact_host
                && a.normalized().is_some()
                && a.normalized() == b.normalized()
        }
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// A profile that is not active is ignored (kept for later).
    pub active: bool,
    pub matcher: Matcher,
    pub overrides: Overrides,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "Novo perfil".into(),
            active: true,
            matcher: Matcher::App(AppMatch::default()),
            overrides: Overrides::default(),
        }
    }
}

impl Profile {
    pub fn is_site(&self) -> bool {
        matches!(self.matcher, Matcher::Site(_))
    }

    pub fn new_app(name: &str, exe: &str) -> Self {
        Self {
            name: name.into(),
            matcher: Matcher::App(AppMatch {
                exe: exe.into(),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    pub fn new_site(name: &str, host: &str) -> Self {
        Self {
            name: name.into(),
            matcher: Matcher::Site(SiteMatch {
                host: host.into(),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// A copy with a fresh id, named "… (copy)" in `language`.
    pub fn duplicate(&self, language: Language) -> Self {
        Self {
            id: new_id(),
            name: Message::new("profiles.copy_name")
                .arg("name", &self.name)
                .render(language),
            ..self.clone()
        }
    }

    pub fn matcher_is_complete(&self) -> bool {
        match &self.matcher {
            Matcher::App(a) => !a.exe.trim().is_empty(),
            Matcher::Site(s) => s.normalized().is_some(),
        }
    }
}

/// Templates offered by "Adicionar a partir de modelo".
pub fn templates(language: Language) -> Vec<Profile> {
    vec![
        Profile::new_app(
            translate(language, "template.file_explorer"),
            "explorer.exe",
        ),
        Profile::new_app("Google Chrome", "chrome.exe"),
        Profile::new_app("Microsoft Edge", "msedge.exe"),
        Profile::new_app("Firefox", "firefox.exe"),
        Profile::new_site("YouTube", "youtube.com"),
        Profile::new_site("Reddit", "reddit.com"),
        Profile::new_site("GitHub", "github.com"),
    ]
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "p{:x}-{:x}-{:x}",
        nanos,
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Result of [`resolve`].
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub settings: Settings,
    /// Caxi is allowed to act in this context.
    pub enabled: bool,
    pub app_profile: Option<usize>,
    pub site_profile: Option<usize>,
}

/// Layers `global` ← app profile ← site profile. Within each kind the most
/// specific active profile wins; ties keep the first in list order.
pub fn resolve(
    global: &Settings,
    profiles: &[Profile],
    process: &ProcessInfo,
    site: Option<&SiteInfo>,
) -> Resolved {
    let best = |score: &dyn Fn(&Profile) -> Option<u32>| -> Option<usize> {
        let mut best: Option<(usize, u32)> = None;
        for (i, p) in profiles.iter().enumerate() {
            if !p.active {
                continue;
            }
            if let Some(s) = score(p) {
                if best.is_none_or(|(_, b)| s > b) {
                    best = Some((i, s));
                }
            }
        }
        best.map(|(i, _)| i)
    };
    let app_profile = best(&|p| match &p.matcher {
        Matcher::App(a) => a.score(process),
        _ => None,
    });
    let site_profile = site.and_then(|s| {
        best(&|p| match &p.matcher {
            Matcher::Site(m) => m.score(s),
            _ => None,
        })
    });

    let mut settings = global.clone();
    let mut enabled = true;
    for idx in [app_profile, site_profile].into_iter().flatten() {
        let o = &profiles[idx].overrides;
        o.apply_to(&mut settings);
        if let Some(e) = o.enabled {
            enabled = e;
        }
    }
    Resolved {
        settings,
        enabled,
        app_profile,
        site_profile,
    }
}

// ───────────── import / export ─────────────

#[derive(Serialize, Deserialize, Default)]
struct Bundle {
    #[serde(default)]
    caxi_profiles: u32,
    #[serde(default)]
    profiles: Vec<Profile>,
}

pub fn export_profiles(profiles: &[&Profile]) -> String {
    let b = Bundle {
        caxi_profiles: 1,
        profiles: profiles
            .iter()
            .map(|p| {
                let mut p = (*p).clone();
                // A full path can contain the Windows user name.
                if let Matcher::App(a) = &mut p.matcher {
                    a.path.clear();
                }
                p
            })
            .collect(),
    };
    toml::to_string_pretty(&b).expect("profiles are serialisable")
}

/// Parses an exported file. Returned profiles get fresh ids, incomplete
/// matchers are rejected and invalid values repaired. `existing_names` is
/// used to avoid duplicate names.
pub fn import_profiles(
    text: &str,
    existing_names: &[String],
    language: Language,
) -> Result<(Vec<Profile>, Vec<Message>), Message> {
    let b: Bundle =
        toml::from_str(text).map_err(|e| Message::new("import.invalid_file").arg("error", e))?;
    if b.caxi_profiles == 0 {
        return Err(Message::new("import.not_export"));
    }
    let mut out: Vec<Profile> = Vec::new();
    let mut notes = Vec::new();
    for mut p in b.profiles {
        if !p.matcher_is_complete() {
            notes.push(Message::new("import.skipped").arg("name", &p.name));
            continue;
        }
        p.id = new_id();
        notes.extend(p.overrides.repair(&Message::raw(&p.name)));
        let mut name = p.name.trim().to_string();
        if name.is_empty() {
            name = translate(language, "import.default_name").into();
        }
        let taken = |n: &str, out: &[Profile]| {
            existing_names.iter().any(|e| e == n) || out.iter().any(|o| o.name == n)
        };
        if taken(&name, &out) {
            let base = Message::new("import.renamed")
                .arg("name", &name)
                .render(language);
            let mut candidate = base.clone();
            let mut i = 2;
            while taken(&candidate, &out) {
                candidate = format!("{base} {i}");
                i += 1;
            }
            name = candidate;
        }
        p.name = name;
        out.push(p);
    }
    if out.is_empty() && notes.is_empty() {
        return Err(Message::new("import.no_profiles"));
    }
    Ok((out, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(exe: &str) -> ProcessInfo {
        ProcessInfo {
            exe: exe.into(),
            title: "Qualquer coisa".into(),
            class_name: "Chrome_WidgetWin_1".into(),
        }
    }

    fn site(s: &str) -> SiteInfo {
        SiteInfo::from_address(s).unwrap()
    }

    #[test]
    fn parses_addresses_as_browsers_show_them() {
        assert_eq!(
            site("https://www.YouTube.com/watch?v=1#t"),
            SiteInfo {
                host: "youtube.com".into(),
                path: "/watch".into()
            }
        );
        assert_eq!(site("github.com/rust-lang/rust").host, "github.com");
        assert_eq!(site("github.com/rust-lang/rust").path, "/rust-lang/rust");
        assert_eq!(site("reddit.com").path, "/");
        assert_eq!(
            site("http://user:pw@old.reddit.com:8080/r/rust").host,
            "old.reddit.com"
        );
        assert_eq!(site("localhost:3000/app").host, "localhost");
    }

    #[test]
    fn rejects_non_addresses() {
        for s in [
            "",
            "como fazer bolo",
            "chrome://settings",
            "about:blank",
            "file:///c:/x",
            "palavra",
            "ex ample.com",
        ] {
            assert!(SiteInfo::from_address(s).is_none(), "{s}");
        }
    }

    #[test]
    fn site_matching_domain_subdomain_path() {
        let m = SiteMatch {
            host: "reddit.com".into(),
            path_prefix: String::new(),
            ..Default::default()
        };
        assert!(m.score(&site("old.reddit.com/r/x")).is_some());
        assert!(m.score(&site("www.reddit.com")).is_some());
        assert!(
            m.score(&site("notreddit.com")).is_none(),
            "no partial label match"
        );
        let wild = SiteMatch {
            host: "*.github.com".into(),
            path_prefix: String::new(),
            ..Default::default()
        };
        assert!(wild.score(&site("gist.github.com")).is_some());
        let p = SiteMatch {
            host: "reddit.com".into(),
            path_prefix: "r/rust".into(),
            ..Default::default()
        };
        assert!(p.score(&site("reddit.com/r/Rust/top")).is_some());
        assert!(p.score(&site("reddit.com/r/linux")).is_none());
    }

    #[test]
    fn app_matching_is_case_insensitive_and_exe_optional() {
        let m = AppMatch {
            exe: "Chrome".into(),
            ..Default::default()
        };
        assert!(m
            .score(&proc("C:\\Program Files\\Google\\chrome.exe"))
            .is_some());
        assert!(m.score(&proc("firefox.exe")).is_none());
        let t = AppMatch {
            exe: "chrome.exe".into(),
            title_contains: "Inbox".into(),
            ..Default::default()
        };
        assert!(t.score(&proc("chrome.exe")).is_none());
        let mut p = proc("chrome.exe");
        p.title = "My INBOX - Mail".into();
        assert_eq!(t.score(&p), Some(2));
        assert!(
            AppMatch::default().score(&p).is_none(),
            "empty matcher never matches"
        );
    }

    fn profiles() -> Vec<Profile> {
        let mut chrome = Profile::new_app("Chrome", "chrome.exe");
        chrome.overrides.appearance.bg_opacity = Some(50);
        chrome.overrides.scroll.sensitivity = Some(12.0);
        let mut yt = Profile::new_site("YouTube", "youtube.com");
        yt.overrides.appearance.bg_opacity = Some(5);
        let mut off = Profile::new_site("Banco", "meubanco.com.br");
        off.overrides.enabled = Some(false);
        vec![chrome, yt, off]
    }

    #[test]
    fn priority_site_over_app_over_global() {
        let g = Settings::default();
        let ps = profiles();
        let global_only = resolve(&g, &ps, &proc("notepad.exe"), None);
        assert_eq!(global_only.settings, g);
        assert!(global_only.enabled);

        let app = resolve(&g, &ps, &proc("chrome.exe"), None);
        assert_eq!(app.app_profile, Some(0));
        assert_eq!(app.settings.appearance.bg_opacity, 50);

        let yt = resolve(
            &g,
            &ps,
            &proc("chrome.exe"),
            Some(&site("youtube.com/watch")),
        );
        assert_eq!(yt.site_profile, Some(1));
        assert_eq!(yt.settings.appearance.bg_opacity, 5, "site wins");
        assert_eq!(
            yt.settings.scroll.sensitivity, 12.0,
            "app setting still inherited"
        );
        assert_eq!(
            yt.settings.appearance.text_opacity, 100,
            "global fills the rest"
        );
    }

    #[test]
    fn profiles_can_disable_caxi_and_inactive_ones_are_ignored() {
        let g = Settings::default();
        let mut ps = profiles();
        let r = resolve(
            &g,
            &ps,
            &proc("chrome.exe"),
            Some(&site("meubanco.com.br/login")),
        );
        assert!(!r.enabled);
        ps[2].active = false;
        assert!(resolve(&g, &ps, &proc("chrome.exe"), Some(&site("meubanco.com.br"))).enabled);
    }

    #[test]
    fn most_specific_profile_wins() {
        let g = Settings::default();
        let mut generic = Profile::new_site("Reddit", "reddit.com");
        generic.overrides.appearance.font_size = Some(10);
        let mut sub = Profile::new_site("Rust sub", "reddit.com");
        if let Matcher::Site(s) = &mut sub.matcher {
            s.path_prefix = "/r/rust".into();
        }
        sub.overrides.appearance.font_size = Some(30);
        let ps = vec![generic, sub];
        let r = resolve(
            &g,
            &ps,
            &proc("firefox.exe"),
            Some(&site("reddit.com/r/rust")),
        );
        assert_eq!(r.settings.appearance.font_size, 30);
        let r = resolve(
            &g,
            &ps,
            &proc("firefox.exe"),
            Some(&site("reddit.com/r/linux")),
        );
        assert_eq!(r.settings.appearance.font_size, 10);
    }

    #[test]
    fn browser_detection() {
        assert!(is_browser("C:\\x\\Chrome.EXE"));
        assert!(is_browser("firefox"));
        assert!(!is_browser("explorer.exe"));
    }

    #[test]
    fn duplicate_gets_new_id_and_name() {
        let p = Profile::new_app("A", "a.exe");
        let d = p.duplicate(Language::PT_BR);
        assert_ne!(p.id, d.id);
        assert_eq!(d.name, "A (cópia)");
        assert_eq!(d.matcher, p.matcher);
    }

    #[test]
    fn ids_are_unique() {
        let ids: std::collections::HashSet<_> = (0..1000).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 1000);
    }

    #[test]
    fn export_import_roundtrip_keeps_overrides() {
        let ps = profiles();
        let refs: Vec<&Profile> = ps.iter().collect();
        let text = export_profiles(&refs);
        let (back, notes) = import_profiles(&text, &[], Language::PT_BR).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(back.len(), 3);
        for (a, b) in ps.iter().zip(&back) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.matcher, b.matcher);
            assert_eq!(a.overrides, b.overrides);
            assert_ne!(a.id, b.id, "imported profiles get fresh ids");
        }
    }

    #[test]
    fn import_renames_duplicates_and_rejects_garbage() {
        let ps = profiles();
        let text = export_profiles(&[&ps[0]]);
        let (back, _) = import_profiles(&text, &["Chrome".to_string()], Language::PT_BR).unwrap();
        assert_eq!(back[0].name, "Chrome (importado)");
        let (again, _) =
            import_profiles(&export_profiles(&[&ps[0], &ps[0]]), &[], Language::PT_BR).unwrap();
        assert_ne!(again[0].name, again[1].name);
        assert!(import_profiles("isto não é toml [", &[], Language::PT_BR).is_err());
        assert!(import_profiles("alphabet = \"asdf\"", &[], Language::PT_BR).is_err());
    }

    #[test]
    fn import_repairs_values_and_skips_incomplete() {
        let text = r#"
caxi_profiles = 1
[[profiles]]
name = "Ruim"
[profiles.matcher.app]
exe = "x.exe"
[profiles.overrides.appearance]
bg_opacity = 250
[[profiles]]
name = "Sem alvo"
[profiles.matcher.app]
exe = ""
"#;
        let (p, notes) = import_profiles(text, &[], Language::PT_BR).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].overrides.appearance.bg_opacity, Some(100));
        assert!(notes
            .iter()
            .any(|n| n.render(Language::PT_BR).contains("Sem alvo")));
    }

    #[test]
    fn toml_shape_of_a_profile() {
        let p = Profile::new_site("GH", "github.com");
        let t = toml::to_string(&p).unwrap();
        assert!(t.contains("[matcher.site]"), "{t}");
        assert_eq!(toml::from_str::<Profile>(&t).unwrap(), p);
    }

    fn site_match(input: &str, exact_host: bool) -> SiteMatch {
        let (host, path_prefix) = parse_site_input(input).unwrap();
        SiteMatch {
            host,
            path_prefix,
            exact_host,
        }
    }

    #[test]
    fn typed_addresses_are_normalised() {
        for s in [
            "youtube.com",
            "www.youtube.com",
            "https://youtube.com",
            "  https://www.YouTube.com/  ",
            "youtube.com/?utm_source=x#top",
            "*.youtube.com",
        ] {
            assert_eq!(
                parse_site_input(s).unwrap(),
                ("youtube.com".into(), String::new()),
                "{s}"
            );
        }
        assert_eq!(
            parse_site_input("https://github.com/RyanBarreto/Caxi/?tab=1").unwrap(),
            ("github.com".into(), "/ryanbarreto/caxi".into())
        );
        assert_eq!(parse_site_input(" "), Err(SiteError::Empty));
        assert_eq!(parse_site_input("chrome://flags"), Err(SiteError::NotWeb));
        for bad in ["youtube", "a..com", "-a.com", "a b.com", ".com"] {
            assert_eq!(parse_site_input(bad), Err(SiteError::Invalid), "{bad}");
        }
    }

    #[test]
    fn lookalike_domains_never_match() {
        let m = site_match("youtube.com", false);
        for s in ["fakeyoutube.com", "youtube.com.example.org", "youtube.co"] {
            assert!(m.score(&site(s)).is_none(), "{s}");
        }
        assert!(m
            .score(&site("https://youtube.com@evil.example/x"))
            .is_none());
    }

    #[test]
    fn subdomains_are_optional() {
        assert!(site_match("youtube.com", false)
            .score(&site("m.youtube.com"))
            .is_some());
        let exact = site_match("youtube.com", true);
        assert!(exact.score(&site("m.youtube.com")).is_none());
        assert!(exact.score(&site("www.youtube.com/watch")).is_some());
    }

    #[test]
    fn a_path_covers_itself_and_descendants_only() {
        let m = site_match("github.com/RyanBarreto", false);
        for ok in [
            "github.com/ryanbarreto",
            "github.com/RyanBarreto/Caxi/issues",
        ] {
            assert!(m.score(&site(ok)).is_some(), "{ok}");
        }
        for no in ["github.com/RyanBarretoX", "github.com/", "github.com/other"] {
            assert!(m.score(&site(no)).is_none(), "{no}");
        }
        let accented = site_match("pt.wikipedia.org/wiki/S%C3%A3o_Paulo", false);
        assert!(accented
            .score(&site("pt.wikipedia.org/wiki/São_Paulo"))
            .is_some());
    }

    #[test]
    fn a_whole_address_pasted_in_2_0_4_now_matches() {
        let m = SiteMatch {
            host: "https://www.youtube.com/".into(),
            ..Default::default()
        };
        assert!(m.score(&site("youtube.com/watch")).is_some());
    }

    #[test]
    fn a_path_profile_beats_a_longer_domain_profile() {
        let page = site("old.reddit.com/r/rust");
        let domain = site_match("old.reddit.com", false).score(&page);
        let path = site_match("reddit.com/r/rust", false).score(&page);
        assert!(path > domain);
    }

    #[test]
    fn conflicts_are_detected_after_normalisation() {
        let a = Profile::new_site("A", "youtube.com");
        let b = Profile::new_site("B", "https://www.youtube.com/");
        let c = Profile::new_app("C", "Code.exe");
        let d = Profile::new_app("D", "C:\\x\\code");
        let mut ps = vec![a, b, c, d];
        assert_eq!(conflicts(&ps, 0), vec![1]);
        assert_eq!(conflicts(&ps, 3), vec![2]);
        ps[1].active = false;
        assert!(
            conflicts(&ps, 0).is_empty(),
            "disabled profiles do not clash"
        );
    }

    #[test]
    fn executable_names_are_normalised() {
        for s in [
            "Code.exe",
            "code",
            "\"C:\\Apps\\CODE.EXE\"",
            "c:/apps/code.exe ",
        ] {
            assert_eq!(normalize_exe(s), "code.exe", "{s}");
        }
    }

    #[test]
    fn leaving_a_context_returns_to_the_global_settings() {
        let g = Settings::default();
        let ps = profiles();
        let yt = resolve(&g, &ps, &proc("chrome.exe"), Some(&site("youtube.com")));
        assert_ne!(yt.settings, g);
        let after = resolve(&g, &ps, &proc("notepad.exe"), None);
        assert_eq!(after.settings, g);
        assert_eq!((after.app_profile, after.site_profile), (None, None));
        assert_eq!(g, Settings::default(), "the global profile is untouched");
    }

    #[test]
    fn export_leaves_out_local_paths() {
        let mut p = Profile::new_app("A", "a.exe");
        if let Matcher::App(a) = &mut p.matcher {
            a.path = "C:\\Users\\maria\\a.exe".into();
        }
        assert!(!export_profiles(&[&p]).contains("maria"));
    }
}
