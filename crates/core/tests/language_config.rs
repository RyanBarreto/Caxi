//! Persistence of the language preference and its independence from profiles.

use std::path::PathBuf;

use caxi_core::{Config, Language, LanguagePreference, ProcessInfo, Profile};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("caxi-lang-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("config.toml")
}

/// A file as written by 2.0.5: no `language` key.
const V2_0_5: &str = r#"
version = 2
enabled = false
theme = "dark"

[global]
alphabet = "jkluio"

[[profiles]]
id = "p1"
name = "Meu navegador"
active = true
[profiles.matcher.app]
exe = "chrome.exe"
title_contains = ""
class_name = ""
[profiles.overrides.scroll]
sensitivity = 20.0
"#;

#[test]
fn a_2_0_5_file_loads_unchanged_and_follows_windows() {
    let path = temp("old");
    std::fs::write(&path, V2_0_5).unwrap();
    let loaded = Config::load(&path);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let c = loaded.config;
    assert_eq!(c.language, LanguagePreference::Auto);
    assert!(!c.enabled);
    assert_eq!(c.global.alphabet, "jkluio");
    assert_eq!(c.profiles[0].name, "Meu navegador");
    assert_eq!(c.profiles[0].overrides.scroll.sensitivity, Some(20.0));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        V2_0_5,
        "not rewritten"
    );
}

#[test]
fn the_choice_is_saved_and_can_return_to_auto() {
    let path = temp("save");
    let mut c = Config::from_toml_str(V2_0_5).unwrap();
    for (pref, word) in [
        (LanguagePreference::Fixed(Language::PT_BR), "pt-BR"),
        (LanguagePreference::Fixed(Language::EN_US), "en-US"),
        (LanguagePreference::Fixed(Language::ES), "es"),
        (LanguagePreference::Auto, "auto"),
    ] {
        c.language = pref;
        c.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("language = \"{word}\"")), "{text}");
        assert_eq!(Config::load(&path).config, c);
    }
}

#[test]
fn an_invalid_value_loses_nothing_else() {
    for bad in ["\"klingon\"", "5", "true", "[1]"] {
        let path = temp("bad");
        std::fs::write(&path, format!("language = {bad}\n{V2_0_5}")).unwrap();
        let c = Config::load(&path).config;
        assert_eq!(c.language, LanguagePreference::Auto, "{bad}");
        assert!(!c.enabled);
        assert_eq!(c.profiles.len(), 1);
    }
}

#[test]
fn salvaging_a_broken_file_keeps_the_language() {
    let path = temp("salvage");
    std::fs::write(
        &path,
        "version = 2\nlanguage = \"es\"\nenabled = \"maybe\"\n",
    )
    .unwrap();
    assert_eq!(
        Config::load(&path).config.language,
        LanguagePreference::Fixed(Language::ES)
    );
}

#[test]
fn profiles_never_change_the_language() {
    let mut c = Config {
        language: LanguagePreference::Fixed(Language::ES),
        ..Config::default()
    };
    let mut p = Profile::new_app("Chrome", "chrome.exe");
    p.overrides.alphabet = Some("jklf".into());
    c.profiles.push(p);
    let process = ProcessInfo {
        exe: "chrome.exe".into(),
        ..Default::default()
    };
    assert_eq!(c.resolve(&process, None).settings.alphabet, "jklf");
    assert_eq!(c.language, LanguagePreference::Fixed(Language::ES));
    let exported = caxi_core::profile::export_profiles(&[&c.profiles[0]]);
    assert!(!exported.contains("language"), "{exported}");
}
