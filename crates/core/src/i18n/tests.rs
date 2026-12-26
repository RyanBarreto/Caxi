use std::collections::BTreeSet;

use super::*;

fn placeholders(s: &str) -> BTreeSet<String> {
    s.split('{')
        .skip(1)
        .filter_map(|p| p.split_once('}'))
        .map(|(name, _)| name.to_string())
        .collect()
}

#[test]
fn every_catalog_parses_and_has_no_empty_text() {
    for i in LANGUAGES {
        let c: Catalog = toml::from_str(i.catalog).unwrap_or_else(|e| panic!("{}: {e}", i.tag));
        assert!(!c.is_empty(), "{}", i.tag);
        for (k, v) in &c {
            assert!(!v.trim().is_empty(), "{}: {k} is empty", i.tag);
        }
    }
}

/// Fails when a key is added to one language and not to the others.
#[test]
fn all_catalogs_have_the_same_keys() {
    let reference: BTreeSet<_> = catalog(Language::FALLBACK).keys().collect();
    for l in Language::all() {
        let keys: BTreeSet<_> = catalog(l).keys().collect();
        let missing: Vec<_> = reference.difference(&keys).collect();
        let extra: Vec<_> = keys.difference(&reference).collect();
        assert!(missing.is_empty(), "{} lacks {missing:?}", l.tag());
        assert!(extra.is_empty(), "{} has unknown {extra:?}", l.tag());
    }
}

#[test]
fn all_catalogs_use_the_same_parameters() {
    for (key, english) in catalog(Language::FALLBACK) {
        for l in Language::all() {
            let other = catalog(l).get(key).map(String::as_str).unwrap_or("");
            assert_eq!(
                placeholders(english),
                placeholders(other),
                "{}: {key}",
                l.tag()
            );
        }
    }
}

#[test]
fn detects_portuguese_english_and_spanish_with_regional_variants() {
    for (tag, want) in [
        ("pt-BR", Language::PT_BR),
        ("pt-PT", Language::PT_BR),
        ("PT_br", Language::PT_BR),
        ("pt", Language::PT_BR),
        ("en-US", Language::EN_US),
        ("en-GB", Language::EN_US),
        ("en_AU.UTF-8", Language::EN_US),
        ("es-ES", Language::ES),
        ("es-MX", Language::ES),
        ("es-419", Language::ES),
        ("es-Latn-AR", Language::ES),
    ] {
        assert_eq!(Language::from_tag(tag), Some(want), "{tag}");
    }
}

#[test]
fn unsupported_or_failed_detection_falls_back_to_english() {
    for tag in ["fr-FR", "de", "zh-Hans-CN", "", "-", "est-EE", "english"] {
        assert_eq!(Language::from_tag(tag), None, "{tag}");
    }
    assert_eq!(Language::from_preferences::<&str>(&[]), None);
    assert_eq!(LanguagePreference::Auto.resolve(None), Language::EN_US);
    // The first supported entry of the Windows list wins.
    assert_eq!(
        Language::from_preferences(&["fr-FR", "es-CO", "en-US"]),
        Some(Language::ES)
    );
}

#[test]
fn manual_choice_wins_and_auto_follows_windows_again() {
    let manual = LanguagePreference::Fixed(Language::ES);
    assert_eq!(manual.resolve(Some(Language::PT_BR)), Language::ES);
    let auto = LanguagePreference::parse("auto");
    assert_eq!(auto.resolve(Some(Language::PT_BR)), Language::PT_BR);
}

#[test]
fn stored_values_round_trip_and_bad_ones_mean_auto() {
    for l in Language::all() {
        let p = LanguagePreference::Fixed(l);
        assert_eq!(LanguagePreference::parse(p.as_tag()), p);
    }
    assert_eq!(
        LanguagePreference::parse("pt_br"),
        LanguagePreference::Fixed(Language::PT_BR)
    );
    for bad in ["", "fr-FR", "es-MX-x", "Português"] {
        assert_eq!(LanguagePreference::parse(bad), LanguagePreference::Auto);
    }
}

#[test]
fn a_missing_translation_falls_back_without_panicking() {
    static PRIMARY: OnceLock<Catalog> = OnceLock::new();
    static ENGLISH: OnceLock<Catalog> = OnceLock::new();
    let primary = PRIMARY.get_or_init(|| Catalog::from([("t.empty".into(), String::new())]));
    let english = ENGLISH.get_or_init(|| {
        Catalog::from([
            ("t.empty".into(), "from English".into()),
            ("t.only_english".into(), "English".into()),
        ])
    });
    assert_eq!(lookup(primary, english, "t.empty"), "from English");
    assert_eq!(lookup(primary, english, "t.only_english"), "English");
    assert_eq!(lookup(primary, english, "t.nowhere"), "t.nowhere");
    assert_eq!(Message::new("t.nowhere").render(Language::ES), "t.nowhere");
}

#[test]
fn parameters_are_filled_in_one_pass() {
    let args = [
        ("name", Cow::Borrowed("{error}")),
        ("error", Cow::Borrowed("x")),
    ];
    assert_eq!(fill("{name}: {error}", &args), "{error}: x");
    assert_eq!(fill("{missing} { {name", &args), "{missing} { {name");
}

#[test]
fn a_kept_message_follows_the_language_it_is_rendered_in() {
    let m = Message::new("validation.site")
        .msg(
            "who",
            Message::new("validation.who_profile").arg("name", "Meu"),
        )
        .msg("error", Message::new("site.empty"));
    assert!(m
        .render(Language::PT_BR)
        .starts_with("Perfil “Meu”: Digite"));
    assert!(m
        .render(Language::EN_US)
        .starts_with("Profile “Meu”: Enter"));
    assert!(m.render(Language::ES).starts_with("Perfil “Meu”: Escriba"));
    assert_eq!(
        Message::raw("os error 5").render(Language::ES),
        "os error 5"
    );
}

#[test]
fn native_names_do_not_depend_on_the_current_language() {
    let names: Vec<_> = Language::all().map(Language::native_name).collect();
    assert_eq!(names, ["Português (Brasil)", "English", "Español"]);
}
