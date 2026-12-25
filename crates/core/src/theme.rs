//! Which colour scheme the settings window uses. This is a property of the
//! interface only: it has nothing to do with the colours of the hint labels
//! (`appearance`), which are never touched by it.

use serde::{Deserialize, Serialize};

/// User preference for the settings window theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    /// Follow the Windows "app mode" (light / dark).
    ///
    /// Also what any unknown value in a hand-edited file turns into, so a typo
    /// never discards the rest of the configuration. (`serde(other)` must sit
    /// on the last variant.)
    #[default]
    #[serde(other)]
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    /// Translation key of the option's name.
    pub fn label_key(self) -> &'static str {
        match self {
            ThemeMode::System => "appearance.theme_system",
            ThemeMode::Light => "appearance.theme_light",
            ThemeMode::Dark => "appearance.theme_dark",
        }
    }

    /// Whether the dark palette applies. `system_is_dark` is what the operating
    /// system reports (`None` when it cannot tell: light is the safe default).
    pub fn is_dark(self, system_is_dark: Option<bool>) -> bool {
        match self {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => system_is_dark.unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn default_is_follow_system() {
        assert_eq!(ThemeMode::default(), ThemeMode::System);
        assert_eq!(Config::default().theme, ThemeMode::System);
    }

    #[test]
    fn resolves_against_the_system_theme() {
        assert!(!ThemeMode::Light.is_dark(Some(true)));
        assert!(ThemeMode::Dark.is_dark(Some(false)));
        assert!(ThemeMode::Dark.is_dark(None));
        assert!(ThemeMode::System.is_dark(Some(true)));
        assert!(!ThemeMode::System.is_dark(Some(false)));
        assert!(
            !ThemeMode::System.is_dark(None),
            "unknown system theme = light"
        );
    }

    #[test]
    fn labels_are_the_three_ui_options() {
        let l: Vec<_> = ThemeMode::ALL
            .iter()
            .map(|m| crate::i18n::translate(crate::Language::PT_BR, m.label_key()))
            .collect();
        assert_eq!(l, ["Seguir o sistema", "Claro", "Escuro"]);
    }

    #[test]
    fn preference_survives_a_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("caxi-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");
        for mode in ThemeMode::ALL {
            let c = Config {
                theme: mode,
                ..Config::default()
            };
            c.save(&path).unwrap();
            let loaded = Config::load(&path);
            assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
            assert_eq!(loaded.config.theme, mode);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn serialised_values_are_stable_words() {
        for (mode, word) in [
            (ThemeMode::System, "system"),
            (ThemeMode::Light, "light"),
            (ThemeMode::Dark, "dark"),
        ] {
            let c = Config {
                theme: mode,
                ..Config::default()
            };
            assert!(
                c.to_toml_string().contains(&format!("theme = \"{word}\"")),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn config_from_before_the_theme_existed_follows_the_system() {
        let old = "version = 2\nenabled = false\ninclude_taskbar = false\n\
                   [global]\nalphabet = \"jkluio\"\n[global.scroll]\nshow_indicator = false\n";
        let c = Config::from_toml_str(old).unwrap();
        assert_eq!(c.theme, ThemeMode::System);
        assert!(!c.enabled);
        assert_eq!(c.global.alphabet, "jkluio");
        assert!(!c.global.scroll.show_indicator);
        assert!(c.global.scroll.auto_hide_indicator, "new default applies");
        assert_eq!(c.global.scroll.indicator_duration_ms, 3000);
    }

    #[test]
    fn unknown_theme_value_falls_back_without_losing_other_settings() {
        let c =
            Config::from_toml_str("version = 2\ntheme = \"solarized\"\nenabled = false\n").unwrap();
        assert_eq!(c.theme, ThemeMode::System);
        assert!(!c.enabled);
    }

    #[test]
    fn theme_does_not_touch_label_appearance() {
        let mut c = Config::default();
        c.global.appearance.bg_opacity = 33;
        c.global.appearance.bg_color = crate::Rgb::new(1, 2, 3);
        let before = c.global.appearance.clone();
        for mode in ThemeMode::ALL {
            c.theme = mode;
            let back = Config::from_toml_str(&c.to_toml_string()).unwrap();
            assert_eq!(back.global.appearance, before);
        }
    }

    #[test]
    fn salvage_keeps_the_theme_when_another_section_is_broken() {
        let dir = std::env::temp_dir().join(format!("caxi-theme-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            "version = 2\ntheme = \"dark\"\nenabled = \"yes please\"\n",
        )
        .unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.config.theme, ThemeMode::Dark);
        assert!(loaded.config.enabled, "broken field back to default");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
