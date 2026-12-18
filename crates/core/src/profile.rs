//! Per-application and per-site profiles: matching, priority, inheritance and
//! import/export. Pure logic; the Windows backend supplies [`ProcessInfo`] and
//! [`SiteInfo`].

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
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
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
        if host.is_empty() || !(host.contains('.') || host == "localhost") {
            return None;
        }
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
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
    let h = h.trim().trim_end_matches('.').to_ascii_lowercase();
    h.strip_prefix("www.").unwrap_or(&h).to_string()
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
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteMatch {
    /// `youtube.com` matches the domain and its subdomains; `*.` prefix is accepted.
    pub host: String,
    /// Optional path prefix such as `/r/rust`.
    pub path_prefix: String,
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
    pub fn score(&self, site: &SiteInfo) -> Option<u32> {
        let pat = normalize_host(self.host.trim().trim_start_matches("*."));
        if pat.is_empty() {
            return None;
        }
        let host_ok = site.host == pat || site.host.ends_with(&format!(".{pat}"));
        if !host_ok {
            return None;
        }
        let prefix = self.path_prefix.trim();
        if !prefix.is_empty() {
            let prefix = if prefix.starts_with('/') {
                prefix.to_string()
            } else {
                format!("/{prefix}")
            };
            if !site.path.to_lowercase().starts_with(&prefix.to_lowercase()) {
                return None;
            }
        }
        // More labels in the pattern and a longer path = more specific.
        Some(1 + pat.split('.').count() as u32 * 100 + prefix.len() as u32)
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

    /// A copy with a fresh id and a "(cópia)" suffix.
    pub fn duplicate(&self) -> Self {
        Self {
            id: new_id(),
            name: format!("{} (cópia)", self.name),
            ..self.clone()
        }
    }

    pub fn matcher_is_complete(&self) -> bool {
        match &self.matcher {
            Matcher::App(a) => !a.exe.trim().is_empty(),
            Matcher::Site(s) => !s.host.trim().is_empty(),
        }
    }
}

/// Templates offered by "Adicionar a partir de modelo".
pub fn templates() -> Vec<Profile> {
    vec![
        Profile::new_app("Explorador de Arquivos", "explorer.exe"),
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
        profiles: profiles.iter().map(|p| (*p).clone()).collect(),
    };
    toml::to_string_pretty(&b).expect("profiles are serialisable")
}

/// Parses an exported file. Returned profiles get fresh ids, incomplete
/// matchers are rejected and invalid values repaired. `existing_names` is
/// used to avoid duplicate names.
pub fn import_profiles(
    text: &str,
    existing_names: &[String],
) -> Result<(Vec<Profile>, Vec<String>), String> {
    let b: Bundle = toml::from_str(text).map_err(|e| format!("arquivo inválido: {e}"))?;
    if b.caxi_profiles == 0 {
        return Err("este arquivo não é uma exportação de perfis do Caxi".into());
    }
    let mut out: Vec<Profile> = Vec::new();
    let mut notes = Vec::new();
    for mut p in b.profiles {
        if !p.matcher_is_complete() {
            notes.push(format!(
                "\"{}\" ignorado: faltam dados de identificação",
                p.name
            ));
            continue;
        }
        p.id = new_id();
        notes.extend(p.overrides.repair(&p.name));
        let mut name = p.name.trim().to_string();
        if name.is_empty() {
            name = "Perfil importado".into();
        }
        let taken = |n: &str, out: &[Profile]| {
            existing_names.iter().any(|e| e == n) || out.iter().any(|o| o.name == n)
        };
        if taken(&name, &out) {
            let base = format!("{name} (importado)");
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
        return Err("o arquivo não contém perfis".into());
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
        };
        assert!(wild.score(&site("gist.github.com")).is_some());
        let p = SiteMatch {
            host: "reddit.com".into(),
            path_prefix: "r/rust".into(),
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
        let d = p.duplicate();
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
        let (back, notes) = import_profiles(&text, &[]).unwrap();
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
        let (back, _) = import_profiles(&text, &["Chrome".to_string()]).unwrap();
        assert_eq!(back[0].name, "Chrome (importado)");
        let (again, _) = import_profiles(&export_profiles(&[&ps[0], &ps[0]]), &[]).unwrap();
        assert_ne!(again[0].name, again[1].name);
        assert!(import_profiles("isto não é toml [", &[]).is_err());
        assert!(import_profiles("alphabet = \"asdf\"", &[]).is_err());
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
        let (p, notes) = import_profiles(text, &[]).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].overrides.appearance.bg_opacity, Some(100));
        assert!(notes.iter().any(|n| n.contains("Sem alvo")));
    }

    #[test]
    fn toml_shape_of_a_profile() {
        let p = Profile::new_site("GH", "github.com");
        let t = toml::to_string(&p).unwrap();
        assert!(t.contains("[matcher.site]"), "{t}");
        assert_eq!(toml::from_str::<Profile>(&t).unwrap(), p);
    }
}
