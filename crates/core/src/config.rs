use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::hotkey::Hotkey;
use crate::i18n::{LanguagePreference, Message};
use crate::profile::{self, ProcessInfo, Profile, Resolved, SiteInfo};
use crate::settings::Settings;
use crate::theme::ThemeMode;

pub const CONFIG_VERSION: u32 = 2;

/// User configuration, stored as TOML (`%APPDATA%\Caxi\config.toml` on Windows).
///
/// Version 1 (the Clickless era) kept `alphabet` and `hotkey` at the top
/// level; they now live in [`Config::global`]. Old files are migrated on load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    /// Master switch (tray / "Ativar").
    pub enabled: bool,
    /// Start Caxi when the user signs in to Windows.
    pub start_with_windows: bool,
    /// Last-resort fallback: if no accessibility pattern can activate an
    /// element, move the mouse there and send a real click. Off by default.
    pub synthetic_click_fallback: bool,
    /// Also label the taskbar when hints are shown for a window.
    pub include_taskbar: bool,
    /// After activating a taskbar item that opens a flyout (hidden icons,
    /// quick settings, calendar, search…), label the flyout automatically.
    pub taskbar_follow_up: bool,
    /// Colour scheme of the settings window (not of the hint labels).
    pub theme: ThemeMode,
    /// Interface language: `"auto"` (follow Windows) or a language tag.
    /// Global on purpose: profiles cannot override it.
    pub language: LanguagePreference,
    /// The global profile: every option, used wherever no profile overrides it.
    pub global: Settings,
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            enabled: true,
            start_with_windows: false,
            synthetic_click_fallback: false,
            include_taskbar: true,
            taskbar_follow_up: true,
            theme: ThemeMode::default(),
            language: LanguagePreference::Auto,
            global: Settings::default(),
            profiles: Vec::new(),
        }
    }
}

/// Outcome of loading: always a usable config, plus notes about what happened.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub config: Config,
    pub warnings: Vec<Message>,
}

impl Config {
    /// Whether any profile has a shortcut that needs the single-key monitor.
    pub fn uses_single_keys(&self) -> bool {
        let global = [
            self.global.hint_hotkey,
            self.global.taskbar_hotkey,
            self.global.scroll_toggle_hotkey,
        ];
        let overrides = self.profiles.iter().filter(|p| p.active).flat_map(|p| {
            [
                p.overrides.hint_hotkey,
                p.overrides.taskbar_hotkey,
                p.overrides.scroll_toggle_hotkey,
            ]
            .into_iter()
            .flatten()
        });
        global
            .into_iter()
            .chain(overrides)
            .any(|h| h.needs_typing_protection())
    }

    pub fn from_toml_str(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }

    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("Config is always serialisable")
    }

    /// Fixes invalid values everywhere and describes what changed.
    pub fn repair(&mut self) -> Vec<Message> {
        let mut w = Vec::new();
        self.version = CONFIG_VERSION;
        w.extend(self.global.repair(&Message::new("validation.who_global")));

        // Two global functions on the same key: the later one goes back to its default.
        let d = Settings::default();
        let g = &mut self.global;
        if g.taskbar_hotkey == g.hint_hotkey {
            g.taskbar_hotkey = d.taskbar_hotkey;
            w.push(Message::new("repair.taskbar_repeated"));
        }
        if g.scroll_toggle_hotkey == g.hint_hotkey || g.scroll_toggle_hotkey == g.taskbar_hotkey {
            g.scroll_toggle_hotkey = d.scroll_toggle_hotkey;
            w.push(Message::new("repair.scroll_repeated"));
        }

        let mut seen = std::collections::HashSet::new();
        for p in &mut self.profiles {
            if p.id.trim().is_empty() || !seen.insert(p.id.clone()) {
                p.id = profile::new_id();
                seen.insert(p.id.clone());
            }
            let label = Message::new("validation.who_profile").arg("name", &p.name);
            w.extend(p.overrides.repair(&label));
        }
        w
    }

    /// Applies the global profile, then the matching app and site profiles.
    pub fn resolve(&self, process: &ProcessInfo, site: Option<&SiteInfo>) -> Resolved {
        profile::resolve(&self.global, &self.profiles, process, site)
    }

    pub fn has_site_profiles(&self) -> bool {
        self.profiles
            .iter()
            .any(|p| p.active && p.is_site() && p.matcher_is_complete())
    }

    /// Loads the config at `path` (see [`Config::load_with_migration`]).
    pub fn load(path: &Path) -> Loaded {
        Self::load_with_migration(path, None)
    }

    /// Loads the config at `path`.
    ///
    /// * Missing file with a `legacy` Clickless file present: its settings are
    ///   migrated and written to `path` (the old file is left untouched).
    /// * Missing file otherwise: defaults are written to `path`.
    /// * Version 1 file: migrated in place.
    /// * Broken file: kept as `<name>.bad`, valid parts salvaged, rest defaults.
    pub fn load_with_migration(path: &Path, legacy: Option<&Path>) -> Loaded {
        let mut warnings = Vec::new();
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Self::first_run(path, legacy, warnings);
            }
            Err(e) => {
                warnings.push(
                    Message::new("config.read_failed")
                        .arg("path", path.display())
                        .arg("error", e),
                );
                return Loaded {
                    config: Config::default(),
                    warnings,
                };
            }
        };

        let (mut config, mut changed) = match text.parse::<toml::Table>() {
            Err(e) => {
                backup_bad_file(path, &mut warnings);
                // Only the short message: the full error quotes lines of the
                // file (site addresses).
                warnings.push(Message::new("config.invalid_toml").arg("error", e.message()));
                (Config::default(), true)
            }
            Ok(table) => {
                let version = table
                    .get("version")
                    .and_then(|v| v.as_integer())
                    .unwrap_or(1);
                if version < 2 {
                    warnings.push(Message::new("config.migrated"));
                    (migrate_v1(&table, &mut warnings), true)
                } else {
                    match Config::from_toml_str(&text) {
                        Ok(c) => (c, false),
                        Err(strict_err) => {
                            backup_bad_file(path, &mut warnings);
                            warnings.push(
                                Message::new("config.salvaging").arg("error", strict_err.message()),
                            );
                            (salvage(&table, &mut warnings), true)
                        }
                    }
                }
            }
        };

        let repairs = config.repair();
        changed |= !repairs.is_empty();
        warnings.extend(repairs);
        if changed {
            if let Err(e) = config.save(path) {
                warnings.push(Message::new("config.rewrite_failed").arg("error", e));
            }
        }
        Loaded { config, warnings }
    }

    fn first_run(path: &Path, legacy: Option<&Path>, mut warnings: Vec<Message>) -> Loaded {
        let mut config = Config::default();
        if let Some(old) = legacy.filter(|p| p.exists()) {
            match fs::read_to_string(old) {
                Ok(text) => match text.parse::<toml::Table>() {
                    Ok(table) => {
                        config = migrate_v1(&table, &mut warnings);
                        warnings.push(Message::new("config.imported").arg("path", old.display()));
                    }
                    Err(e) => warnings.push(Message::new("config.old_unreadable").arg("error", e)),
                },
                Err(e) => warnings.push(Message::new("config.old_read_failed").arg("error", e)),
            }
            warnings.extend(config.repair());
        }
        if let Err(e) = config.save(path) {
            warnings.push(
                Message::new("config.create_failed")
                    .arg("path", path.display())
                    .arg("error", e),
            );
        }
        Loaded { config, warnings }
    }

    /// Writes the config atomically (temp file + rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = sibling_with_suffix(path, ".tmp");
        fs::write(&tmp, self.to_toml_string())?;
        fs::rename(&tmp, path)
    }
}

/// Converts a version-1 (Clickless) table. Invalid fields keep their defaults.
pub fn migrate_v1(table: &toml::Table, warnings: &mut Vec<Message>) -> Config {
    let mut c = Config::default();
    if let Some(v) = table.get("alphabet").and_then(|v| v.as_str()) {
        c.global.alphabet = v.to_string();
    }
    if let Some(v) = table.get("hotkey").and_then(|v| v.as_str()) {
        match v.parse::<Hotkey>() {
            Ok(h) => c.global.hint_hotkey = h,
            Err(e) => warnings.push(Message::new("config.old_hotkey").msg("error", e.message())),
        }
    }
    if let Some(b) = table.get("enabled").and_then(|v| v.as_bool()) {
        c.enabled = b;
    }
    if let Some(b) = table.get("start_with_windows").and_then(|v| v.as_bool()) {
        c.start_with_windows = b;
    }
    if let Some(b) = table
        .get("synthetic_click_fallback")
        .and_then(|v| v.as_bool())
    {
        c.synthetic_click_fallback = b;
    }
    c
}

/// Reads whatever top-level sections of a v2 file still parse.
fn salvage(table: &toml::Table, warnings: &mut Vec<Message>) -> Config {
    let mut c = Config::default();
    let one = |k: &str, v: &toml::Value| -> Option<Config> {
        let mut t = toml::Table::new();
        t.insert(k.to_string(), v.clone());
        toml::to_string(&t)
            .ok()
            .and_then(|s| Config::from_toml_str(&s).ok())
    };
    for (k, v) in table {
        match k.as_str() {
            "profiles" => {
                if let Some(arr) = v.as_array() {
                    for item in arr {
                        match item.clone().try_into::<Profile>() {
                            Ok(p) => c.profiles.push(p),
                            Err(e) => {
                                warnings.push(Message::new("config.bad_profile").arg("error", e))
                            }
                        }
                    }
                }
            }
            "global" => match one(k, v) {
                Some(p) => c.global = p.global,
                None => {
                    // Try its sub-sections separately.
                    if let Some(t) = v.as_table() {
                        for (sk, sv) in t {
                            let mut inner = toml::Table::new();
                            inner.insert(sk.clone(), sv.clone());
                            let mut outer = toml::Table::new();
                            outer.insert("global".into(), toml::Value::Table(inner));
                            if let Some(p) = toml::to_string(&outer)
                                .ok()
                                .and_then(|s| Config::from_toml_str(&s).ok())
                            {
                                match sk.as_str() {
                                    "alphabet" => c.global.alphabet = p.global.alphabet,
                                    "hint_hotkey" => c.global.hint_hotkey = p.global.hint_hotkey,
                                    "taskbar_hotkey" => {
                                        c.global.taskbar_hotkey = p.global.taskbar_hotkey
                                    }
                                    "scroll_toggle_hotkey" => {
                                        c.global.scroll_toggle_hotkey =
                                            p.global.scroll_toggle_hotkey
                                    }
                                    "typing_protection" => {
                                        c.global.typing_protection = p.global.typing_protection
                                    }
                                    "appearance" => c.global.appearance = p.global.appearance,
                                    "scroll" => c.global.scroll = p.global.scroll,
                                    _ => {}
                                }
                            } else {
                                warnings
                                    .push(Message::new("config.bad_section").arg("section", sk));
                            }
                        }
                    }
                }
            },
            "enabled"
            | "start_with_windows"
            | "synthetic_click_fallback"
            | "include_taskbar"
            | "taskbar_follow_up"
            | "theme"
            | "language" => {
                if let Some(p) = one(k, v) {
                    match k.as_str() {
                        "enabled" => c.enabled = p.enabled,
                        "start_with_windows" => c.start_with_windows = p.start_with_windows,
                        "synthetic_click_fallback" => {
                            c.synthetic_click_fallback = p.synthetic_click_fallback
                        }
                        "include_taskbar" => c.include_taskbar = p.include_taskbar,
                        "theme" => c.theme = p.theme,
                        "language" => c.language = p.language,
                        _ => c.taskbar_follow_up = p.taskbar_follow_up,
                    }
                }
            }
            _ => {}
        }
    }
    c
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

fn backup_bad_file(path: &Path, warnings: &mut Vec<Message>) {
    let bad = sibling_with_suffix(path, ".bad");
    match fs::copy(path, &bad) {
        Ok(_) => warnings.push(Message::new("config.backup_saved").arg("path", bad.display())),
        Err(e) => warnings.push(Message::new("config.backup_failed").arg("error", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::validate_alphabet;

    fn pt(m: &Message) -> String {
        m.render(crate::Language::PT_BR)
    }

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("caxi-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("sub").join("config.toml")
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_toml_str("").unwrap(), Config::default());
    }

    #[test]
    fn defaults_match_requirements() {
        let d = Config::default();
        assert_eq!(d.global.alphabet, "asdfghjkl");
        assert!(!d.start_with_windows, "autostart must be off by default");
        assert!(d.enabled && d.include_taskbar);
        assert_eq!(d.global.hint_hotkey, Hotkey::DEFAULT);
        assert_eq!(d.global.scroll_toggle_hotkey.to_string(), "Ctrl+Alt+S");
        assert!(d.global.hotkey_conflicts().is_empty());
        assert!(validate_alphabet(&d.global.alphabet).is_ok());
    }

    #[test]
    fn the_monitor_is_only_needed_for_single_keys() {
        let mut c = Config::default();
        assert!(!c.uses_single_keys());
        c.global.hint_hotkey = "F13".parse().unwrap();
        assert!(!c.uses_single_keys());
        let mut p = crate::Profile::default();
        p.overrides.taskbar_hotkey = Some("X".parse().unwrap());
        c.profiles.push(p);
        assert!(c.uses_single_keys());
        c.profiles[0].active = false;
        assert!(!c.uses_single_keys());
    }

    #[test]
    fn missing_file_is_created_with_defaults() {
        let path = temp_path("missing");
        let loaded = Config::load(&path);
        assert_eq!(loaded.config, Config::default());
        assert!(loaded.warnings.is_empty());
        assert!(path.exists());
    }

    #[test]
    fn save_then_load_roundtrip_with_profiles() {
        let path = temp_path("roundtrip");
        let mut c = Config {
            enabled: false,
            ..Config::default()
        };
        c.global.appearance.bg_opacity = 3;
        c.global.scroll.speeds = [0.25, 1.5, 3.0, 9.0];
        let mut p = Profile::new_site("YT", "youtube.com");
        p.overrides.appearance.text_opacity = Some(40);
        p.overrides.enabled = Some(false);
        c.profiles.push(p);
        c.save(&path).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.config, c);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    }

    #[test]
    fn v2_0_2_file_with_the_removed_diagnostics_key_still_loads() {
        // Caxi 2.0.2 wrote `diagnostics`; 2.0.3 no longer has that option and
        // must read such files as if the key were not there.
        let path = temp_path("v202");
        write(
            &path,
            "version = 2\nenabled = false\nstart_with_windows = true\n\
             include_taskbar = false\ntaskbar_follow_up = false\n\
             diagnostics = true\ntheme = \"dark\"\n\n\
             [global]\nalphabet = \"jkluio\"\n",
        );
        let loaded = Config::load(&path);
        let c = &loaded.config;
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert!(!c.enabled && c.start_with_windows);
        assert!(!c.include_taskbar && !c.taskbar_follow_up);
        assert_eq!(c.theme, ThemeMode::Dark);
        assert_eq!(c.global.alphabet, "jkluio");
    }

    #[test]
    fn migrates_v1_file_in_place() {
        let path = temp_path("v1");
        write(
            &path,
            "alphabet = \"jkluio\"\nhotkey = \"Ctrl+Shift+Space\"\nenabled = false\n\
             start_with_windows = true\nsynthetic_click_fallback = true\n",
        );
        let loaded = Config::load(&path);
        let c = &loaded.config;
        assert_eq!(c.global.alphabet, "jkluio");
        assert_eq!(c.global.hint_hotkey.to_string(), "Ctrl+Shift+Space");
        assert!(!c.enabled && c.start_with_windows && c.synthetic_click_fallback);
        assert_eq!(c.version, 2);
        assert!(loaded.warnings.iter().any(|w| pt(w).contains("migradas")));
        // The rewritten file is v2 and stable on the next load.
        let again = Config::load(&path);
        assert_eq!(again.config, *c);
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
    }

    #[test]
    fn imports_old_clickless_directory_once() {
        let new = temp_path("legacy-new");
        let old = temp_path("legacy-old");
        write(
            &old,
            "alphabet = \"qwerty\"\nhotkey = \"Alt+F9\"\nenabled = false\n",
        );
        let loaded = Config::load_with_migration(&new, Some(&old));
        assert_eq!(loaded.config.global.alphabet, "qwerty");
        assert_eq!(loaded.config.global.hint_hotkey.to_string(), "Alt+F9");
        assert!(!loaded.config.enabled);
        assert!(loaded.warnings.iter().any(|w| pt(w).contains("importadas")));
        assert!(old.exists(), "the old file is never deleted");
        assert!(new.exists());
        // Second start: the new file wins, the old one is not read again.
        write(&old, "alphabet = \"zxcvbn\"\n");
        let second = Config::load_with_migration(&new, Some(&old));
        assert_eq!(second.config.global.alphabet, "qwerty");
    }

    #[test]
    fn migration_repairs_invalid_old_values() {
        let path = temp_path("v1-bad");
        write(
            &path,
            "alphabet = \"aa\"\nhotkey = \"Shift+A\"\nenabled = false\n",
        );
        let loaded = Config::load(&path);
        assert_eq!(loaded.config.global.alphabet, "asdfghjkl");
        assert_eq!(loaded.config.global.hint_hotkey, Hotkey::DEFAULT);
        assert!(!loaded.config.enabled, "valid fields survive");
    }

    #[test]
    fn warnings_do_not_quote_the_config_file() {
        let dir = std::env::temp_dir().join(format!("caxi-private-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        fs::write(&path, "version = 2\nurl = \"private.example/secret\n").unwrap();
        let loaded = Config::load_with_migration(&path, None);
        assert!(!loaded.warnings.is_empty());
        assert!(loaded
            .warnings
            .iter()
            .all(|w| crate::Language::all().all(|l| !w.render(l).contains("private.example"))));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn broken_toml_is_backed_up_and_replaced() {
        let path = temp_path("broken");
        write(&path, "this is [not toml");
        let loaded = Config::load(&path);
        assert_eq!(loaded.config, Config::default());
        assert!(sibling_with_suffix(&path, ".bad").exists());
        assert!(Config::from_toml_str(&fs::read_to_string(&path).unwrap()).is_ok());
    }

    #[test]
    fn v2_with_one_bad_section_salvages_the_rest() {
        let path = temp_path("salvage");
        write(
            &path,
            "version = 2\nenabled = false\n[global]\nalphabet = \"jkluio\"\n\
             [global.appearance]\nbg_color = \"not-a-colour\"\n\
             [global.scroll]\nsensitivity = 12.0\n\
             [[profiles]]\nname = \"Bom\"\n[profiles.matcher.app]\nexe = \"a.exe\"\n\
             [[profiles]]\nname = \"Ruim\"\nmatcher = 5\n",
        );
        let loaded = Config::load(&path);
        let c = &loaded.config;
        assert!(!c.enabled);
        assert_eq!(
            c.global.alphabet, "jkluio",
            "valid sibling fields of a broken section survive"
        );
        assert_eq!(c.global.scroll.sensitivity, 12.0);
        assert_eq!(c.global.appearance, Default::default());
        assert_eq!(c.profiles.len(), 1);
        assert_eq!(c.profiles[0].name, "Bom");
        assert!(sibling_with_suffix(&path, ".bad").exists());
    }

    #[test]
    fn invalid_values_are_repaired_and_duplicate_ids_fixed() {
        let path = temp_path("repair");
        let mut c = Config::default();
        c.global.appearance.bg_opacity = 250;
        c.global.taskbar_hotkey = c.global.hint_hotkey;
        let mut a = Profile::new_app("A", "a.exe");
        let mut b = Profile::new_app("B", "b.exe");
        b.id = a.id.clone();
        a.overrides.scroll.sensitivity = Some(500.0);
        c.profiles = vec![a, b];
        write(&path, &c.to_toml_string());
        let loaded = Config::load(&path);
        let r = &loaded.config;
        assert_eq!(r.global.appearance.bg_opacity, 100);
        assert_eq!(r.global.taskbar_hotkey, Hotkey::DEFAULT_TASKBAR);
        assert_ne!(r.profiles[0].id, r.profiles[1].id);
        assert_eq!(r.profiles[0].overrides.scroll.sensitivity, Some(40.0));
        assert!(!loaded.warnings.is_empty());
    }

    #[test]
    fn resolve_uses_profiles() {
        let mut c = Config::default();
        let mut p = Profile::new_app("Chrome", "chrome.exe");
        p.overrides.appearance.bg_opacity = Some(0);
        c.profiles.push(p);
        let proc = ProcessInfo {
            exe: "chrome.exe".into(),
            ..Default::default()
        };
        assert_eq!(c.resolve(&proc, None).settings.appearance.bg_opacity, 0);
        assert!(!c.has_site_profiles());
        c.profiles.push(Profile::new_site("YT", "youtube.com"));
        assert!(c.has_site_profiles());
    }
}

#[cfg(test)]
mod compat_2_0_4 {
    use super::*;
    use crate::profile::{Matcher, SiteInfo};

    /// Shape written by 2.0.4: no `path` and no `exact_host` keys.
    const OLD: &str = r##"
version = 2
enabled = true

[global.scroll]
sensitivity = 12.0

[[profiles]]
id = "p1"
name = "Chrome"
active = true
[profiles.matcher.app]
exe = "chrome.exe"
title_contains = ""
class_name = ""
[profiles.overrides.appearance]
bg_color = "#FF0000"

[[profiles]]
id = "p2"
name = "YouTube"
active = true
[profiles.matcher.site]
host = "youtube.com"
path_prefix = ""
[profiles.overrides.scroll]
sensitivity = 20.0
"##;

    #[test]
    fn loads_unchanged_and_resolves_as_before() {
        let mut c = Config::from_toml_str(OLD).unwrap();
        assert!(c.repair().is_empty());
        let chrome = ProcessInfo {
            exe: "chrome.exe".into(),
            ..Default::default()
        };
        let site = SiteInfo::from_address("m.youtube.com/watch").unwrap();
        let r = c.resolve(&chrome, Some(&site));
        assert_eq!(r.settings.scroll.sensitivity, 20.0);
        assert_eq!(
            r.settings.appearance.bg_color.to_hex(),
            "#FF0000",
            "a site profile that only changes scrolling keeps the app's colour"
        );
        assert!(matches!(&c.profiles[1].matcher, Matcher::Site(s) if !s.exact_host));
        let out = c.to_toml_string();
        assert!(!out.contains("exact_host"), "{out}");
        assert!(!out.contains("path = "), "{out}");
        assert_eq!(Config::from_toml_str(&out).unwrap(), c);
    }
}
