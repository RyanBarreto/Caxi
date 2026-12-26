//! The set of options that can differ per context, and the sparse
//! "overrides" that profiles use to change only some of them.

use serde::{Deserialize, Serialize};

use crate::appearance::Appearance;
use crate::color::Rgb;
use crate::hints::validate_alphabet;
use crate::hotkey::Hotkey;
use crate::i18n::Message;
use crate::scroll::{ScrollDelivery, ScrollKeys, ScrollSettings, SPEED_COUNT};

pub const DEFAULT_ALPHABET: &str = "asdfghjkl";

/// Defines `$name` (a struct of `Option` fields) that can be laid over a `$base`.
macro_rules! overrides {
    ($(#[$m:meta])* $name:ident for $base:ident { $($f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name {
            $(
                #[serde(skip_serializing_if = "Option::is_none")]
                pub $f: Option<$t>,
            )*
        }
        impl $name {
            /// Replaces the fields of `base` that this override sets.
            pub fn apply_to(&self, base: &mut $base) {
                $( if let Some(v) = &self.$f { base.$f = v.clone(); } )*
            }
            /// Number of options this override changes.
            pub fn count(&self) -> usize {
                0 $( + usize::from(self.$f.is_some()) )*
            }
            pub fn is_empty(&self) -> bool {
                self.count() == 0
            }
        }
    };
}

overrides!(AppearanceOverrides for Appearance {
    bg_color: Rgb,
    bg_opacity: u8,
    text_color: Rgb,
    text_opacity: u8,
    border_enabled: bool,
    border_color: Rgb,
    border_opacity: u8,
    font_size: u8,
    font_weight: u16,
    label_padding: u8,
    corner_radius: u8,
});

overrides!(ScrollOverrides for ScrollSettings {
    speeds: [f32; SPEED_COUNT],
    default_speed: u8,
    sensitivity: f32,
    smooth: bool,
    acceleration: bool,
    accel_time_ms: u32,
    max_speed: f32,
    vertical: bool,
    horizontal: bool,
    delivery: ScrollDelivery,
    show_indicator: bool,
    auto_hide_indicator: bool,
    indicator_duration_ms: u32,
    exit_on_focus_change: bool,
    pass_through_in_text_fields: bool,
    keys: ScrollKeys,
});

/// What shortcuts made of a single key do while the user may be typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypingProtection {
    /// They step aside while a text field has the focus.
    #[default]
    Smart,
    /// They also act in ordinary text fields. Passwords, terminals and places
    /// Caxi cannot identify are still left alone.
    Always,
    /// Single-key shortcuts do nothing; combinations keep working.
    Off,
}

impl TypingProtection {
    pub const ALL: [TypingProtection; 3] = [Self::Smart, Self::Always, Self::Off];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Smart => "protection.smart",
            Self::Always => "protection.always",
            Self::Off => "protection.off",
        }
    }
}

/// Every per-context option. The global profile holds a full copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub alphabet: String,
    pub hint_hotkey: Hotkey,
    pub taskbar_hotkey: Hotkey,
    pub scroll_toggle_hotkey: Hotkey,
    pub typing_protection: TypingProtection,
    pub appearance: Appearance,
    pub scroll: ScrollSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            alphabet: DEFAULT_ALPHABET.into(),
            hint_hotkey: Hotkey::DEFAULT,
            taskbar_hotkey: Hotkey::DEFAULT_TASKBAR,
            scroll_toggle_hotkey: Hotkey::DEFAULT_SCROLL,
            typing_protection: TypingProtection::Smart,
            appearance: Appearance::default(),
            scroll: ScrollSettings::default(),
        }
    }
}

/// Options a profile changes; everything else is inherited.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Overrides {
    /// `Some(false)` turns Caxi off in this context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alphabet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint_hotkey: Option<Hotkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taskbar_hotkey: Option<Hotkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scroll_toggle_hotkey: Option<Hotkey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typing_protection: Option<TypingProtection>,
    #[serde(skip_serializing_if = "AppearanceOverrides::is_empty")]
    pub appearance: AppearanceOverrides,
    #[serde(skip_serializing_if = "ScrollOverrides::is_empty")]
    pub scroll: ScrollOverrides,
}

impl Overrides {
    pub fn apply_to(&self, base: &mut Settings) {
        if let Some(v) = &self.alphabet {
            base.alphabet = v.clone();
        }
        if let Some(v) = self.hint_hotkey {
            base.hint_hotkey = v;
        }
        if let Some(v) = self.taskbar_hotkey {
            base.taskbar_hotkey = v;
        }
        if let Some(v) = self.scroll_toggle_hotkey {
            base.scroll_toggle_hotkey = v;
        }
        if let Some(v) = self.typing_protection {
            base.typing_protection = v;
        }
        self.appearance.apply_to(&mut base.appearance);
        self.scroll.apply_to(&mut base.scroll);
    }

    pub fn count(&self) -> usize {
        usize::from(self.enabled.is_some())
            + usize::from(self.alphabet.is_some())
            + usize::from(self.hint_hotkey.is_some())
            + usize::from(self.taskbar_hotkey.is_some())
            + usize::from(self.scroll_toggle_hotkey.is_some())
            + usize::from(self.typing_protection.is_some())
            + self.appearance.count()
            + self.scroll.count()
    }

    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Drops or fixes invalid values. `inherited` is what the override sits on.
    pub fn repair(&mut self, label: &Message) -> Vec<Message> {
        let mut w = Vec::new();
        if let Some(a) = &self.alphabet {
            match validate_alphabet(a) {
                Ok(v) => self.alphabet = Some(v),
                Err(e) => {
                    w.push(problem("repair.letters_ignored", label, e.message()));
                    self.alphabet = None;
                }
            }
        }
        for (name, slot) in [
            ("repair.hint_ignored", &mut self.hint_hotkey),
            ("repair.taskbar_ignored", &mut self.taskbar_hotkey),
            ("repair.scroll_ignored", &mut self.scroll_toggle_hotkey),
        ] {
            if let Some(h) = slot {
                if let Err(e) = h.validate() {
                    w.push(problem(name, label, e.message()));
                    *slot = None;
                }
            }
        }
        // Clamp via a scratch copy of the defaults.
        let mut a = Appearance::default();
        self.appearance.apply_to(&mut a);
        let mut clamped = a.clone();
        if clamped.clamp() {
            w.push(Message::new("repair.appearance_values").msg("who", label.clone()));
            let o = &mut self.appearance;
            macro_rules! fix {
                ($($f:ident),*) => { $( if o.$f.is_some() { o.$f = Some(clamped.$f.clone()); } )* };
            }
            fix!(
                bg_opacity,
                text_opacity,
                border_opacity,
                font_size,
                font_weight,
                label_padding,
                corner_radius
            );
        }
        let mut s = ScrollSettings::default();
        self.scroll.apply_to(&mut s);
        let before = s.clone();
        let sw = s.repair();
        if s != before {
            w.extend(sw.into_iter().map(|m| with_label(label, m)));
            let o = &mut self.scroll;
            macro_rules! fix {
                ($($f:ident),*) => { $( if o.$f.is_some() { o.$f = Some(s.$f.clone()); } )* };
            }
            fix!(
                speeds,
                default_speed,
                sensitivity,
                max_speed,
                accel_time_ms,
                indicator_duration_ms,
                keys
            );
        }
        w
    }
}

fn problem(key: &'static str, who: &Message, error: Message) -> Message {
    Message::new(key)
        .msg("who", who.clone())
        .msg("error", error)
}

fn with_label(who: &Message, detail: Message) -> Message {
    Message::new("repair.with_who")
        .msg("who", who.clone())
        .msg("detail", detail)
}

/// Two functions (translation keys `a` and `b`) sharing one shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflict {
    pub a: &'static str,
    pub b: &'static str,
    pub hotkey: Hotkey,
}

impl Settings {
    /// Fixes invalid values in place and describes what was changed.
    pub fn repair(&mut self, label: &Message) -> Vec<Message> {
        let mut w = Vec::new();
        let d = Settings::default();
        match validate_alphabet(&self.alphabet) {
            Ok(a) => self.alphabet = a,
            Err(e) => {
                w.push(problem("repair.letters_reset", label, e.message()));
                self.alphabet = d.alphabet.clone();
            }
        }
        for (name, slot, def) in [
            ("repair.hint_reset", &mut self.hint_hotkey, d.hint_hotkey),
            (
                "repair.taskbar_reset",
                &mut self.taskbar_hotkey,
                d.taskbar_hotkey,
            ),
            (
                "repair.scroll_reset",
                &mut self.scroll_toggle_hotkey,
                d.scroll_toggle_hotkey,
            ),
        ] {
            if let Err(e) = slot.validate() {
                w.push(problem(name, label, e.message()));
                *slot = def;
            }
        }
        if self.appearance.clamp() {
            w.push(Message::new("repair.appearance").msg("who", label.clone()));
        }
        w.extend(
            self.scroll
                .repair()
                .into_iter()
                .map(|m| with_label(label, m)),
        );
        for (function, hotkey) in self.single_key_scroll_clashes() {
            let (slot, def) = match function {
                "validation.function_hint" => (&mut self.hint_hotkey, d.hint_hotkey),
                "validation.function_taskbar" => (&mut self.taskbar_hotkey, d.taskbar_hotkey),
                _ => (&mut self.scroll_toggle_hotkey, d.scroll_toggle_hotkey),
            };
            *slot = def;
            w.push(
                Message::new("repair.single_scroll")
                    .msg("who", label.clone())
                    .arg("hotkey", hotkey),
            );
        }
        w
    }

    /// Single-key shortcuts that are also a scroll-mode key. While the mode
    /// is on, the key scrolls, so the shortcut could never be relied on.
    pub fn single_key_scroll_clashes(&self) -> Vec<(&'static str, Hotkey)> {
        let scroll: Vec<_> = self.scroll.keys.bindings().iter().map(|b| b.0).collect();
        [
            ("validation.function_hint", self.hint_hotkey),
            ("validation.function_taskbar", self.taskbar_hotkey),
            ("validation.function_scroll", self.scroll_toggle_hotkey),
        ]
        .into_iter()
        .filter(|(_, h)| !h.has_modifier() && scroll.contains(&h.key))
        .collect()
    }

    /// Pairs of functions that were given the same global shortcut.
    pub fn hotkey_conflicts(&self) -> Vec<HotkeyConflict> {
        let list = [
            ("validation.function_hint", self.hint_hotkey),
            ("validation.function_taskbar", self.taskbar_hotkey),
            ("validation.function_scroll", self.scroll_toggle_hotkey),
        ];
        let mut out = Vec::new();
        for i in 0..list.len() {
            for j in i + 1..list.len() {
                if list[i].1.overlaps(&list[j].1) {
                    out.push(HotkeyConflict {
                        a: list[i].0,
                        b: list[j].0,
                        hotkey: list[i].1,
                    });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_override_changes_nothing() {
        let mut s = Settings::default();
        Overrides::default().apply_to(&mut s);
        assert_eq!(s, Settings::default());
        assert!(Overrides::default().is_empty());
    }

    #[test]
    fn override_changes_only_selected_fields() {
        let mut o = Overrides::default();
        o.appearance.bg_opacity = Some(10);
        o.scroll.sensitivity = Some(20.0);
        o.alphabet = Some("jkl;".replace(';', "f"));
        assert_eq!(o.count(), 3);
        let mut s = Settings::default();
        o.apply_to(&mut s);
        assert_eq!(s.appearance.bg_opacity, 10);
        assert_eq!(
            s.appearance.text_opacity, 100,
            "untouched field is inherited"
        );
        assert_eq!(s.scroll.sensitivity, 20.0);
        assert_eq!(s.alphabet, "jklf");
        assert_eq!(s.scroll.speeds, ScrollSettings::default().speeds);
    }

    #[test]
    fn overrides_serialise_sparsely() {
        let mut o = Overrides::default();
        o.appearance.font_size = Some(20);
        let t = toml::to_string(&o).unwrap();
        assert!(t.contains("font_size = 20"), "{t}");
        assert!(!t.contains("bg_color"), "{t}");
        assert!(!t.contains("scroll"), "{t}");
        assert_eq!(toml::from_str::<Overrides>(&t).unwrap(), o);
    }

    #[test]
    fn invalid_overrides_are_dropped_or_clamped() {
        let mut o = Overrides {
            alphabet: Some("aa".into()),
            hint_hotkey: Some("Shift+A".parse().unwrap()),
            ..Default::default()
        };
        o.appearance.font_size = Some(200);
        o.scroll.sensitivity = Some(-1.0);
        let w = o.repair(&Message::raw("Perfil X"));
        assert!(w.len() >= 3, "{w:?}");
        assert_eq!(o.alphabet, None);
        assert_eq!(o.hint_hotkey, None);
        assert_eq!(o.appearance.font_size, Some(48));
        assert_eq!(o.scroll.sensitivity, Some(1.0));
    }

    #[test]
    fn detects_duplicate_global_hotkeys() {
        let s = Settings {
            taskbar_hotkey: Hotkey::DEFAULT,
            ..Default::default()
        };
        let c = s.hotkey_conflicts();
        assert_eq!(c.len(), 1);
        assert_eq!(
            (c[0].a, c[0].b),
            ("validation.function_hint", "validation.function_taskbar")
        );
        assert!(Settings::default().hotkey_conflicts().is_empty());
    }

    #[test]
    fn single_keys_coexist_with_combinations_but_not_with_scroll_keys() {
        let mut s = Settings {
            hint_hotkey: "Z".parse().unwrap(),
            taskbar_hotkey: "Ctrl+Z".parse().unwrap(),
            scroll_toggle_hotkey: "Ctrl+Shift+Z".parse().unwrap(),
            ..Default::default()
        };
        assert!(s.hotkey_conflicts().is_empty());
        assert!(s.single_key_scroll_clashes().is_empty());
        s.taskbar_hotkey = "Z".parse().unwrap();
        assert_eq!(s.hotkey_conflicts().len(), 1);
        // J scrolls down by default.
        s.taskbar_hotkey = "J".parse().unwrap();
        assert_eq!(s.single_key_scroll_clashes().len(), 1);
        assert!(!s.repair(&Message::raw("Global")).is_empty());
        assert_eq!(s.taskbar_hotkey, Settings::default().taskbar_hotkey);
        assert_eq!(s.hint_hotkey.to_string(), "Z");
    }

    #[test]
    fn single_key_settings_survive_a_save_and_load() {
        let s = Settings {
            hint_hotkey: "Ctrl".parse().unwrap(),
            taskbar_hotkey: "X".parse().unwrap(),
            scroll_toggle_hotkey: "PageDown".parse().unwrap(),
            ..Default::default()
        };
        let text = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), s);
    }

    #[test]
    fn settings_repair_restores_defaults() {
        let mut s = Settings {
            alphabet: "!!".into(),
            hint_hotkey: "Shift+A".parse().unwrap(),
            ..Default::default()
        };
        s.appearance.bg_opacity = 200;
        let w = s.repair(&Message::raw("Global"));
        assert!(w.len() >= 3);
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn indicator_overrides_apply_and_inherit() {
        let mut o = Overrides::default();
        o.scroll.auto_hide_indicator = Some(false);
        o.scroll.indicator_duration_ms = Some(6000);
        assert_eq!(o.count(), 2);
        let mut s = Settings::default();
        o.apply_to(&mut s);
        assert!(!s.scroll.auto_hide_indicator);
        assert_eq!(s.scroll.indicator_duration_ms, 6000);
        assert!(s.scroll.show_indicator, "untouched field is inherited");
        // Sparse serialisation: only what the profile changes is written.
        let t = toml::to_string(&o).unwrap();
        assert!(t.contains("auto_hide_indicator = false"), "{t}");
        assert!(!t.contains("show_indicator"), "{t}");
        assert_eq!(toml::from_str::<Overrides>(&t).unwrap(), o);
    }

    #[test]
    fn profile_without_indicator_fields_still_loads_and_inherits() {
        let old = "enabled = true\n[scroll]\nsensitivity = 20.0\n";
        let o: Overrides = toml::from_str(old).unwrap();
        assert_eq!(o.scroll.auto_hide_indicator, None);
        assert_eq!(o.scroll.indicator_duration_ms, None);
        let mut base = Settings::default();
        base.scroll.indicator_duration_ms = 5000;
        o.apply_to(&mut base);
        assert_eq!(base.scroll.sensitivity, 20.0);
        assert_eq!(
            base.scroll.indicator_duration_ms, 5000,
            "inherited from global"
        );
    }

    #[test]
    fn invalid_indicator_duration_in_a_profile_is_clamped() {
        let mut o = Overrides::default();
        o.scroll.indicator_duration_ms = Some(60_000);
        let w = o.repair(&Message::raw("Perfil X"));
        assert!(!w.is_empty());
        assert_eq!(o.scroll.indicator_duration_ms, Some(10_000));
        let mut o = Overrides::default();
        o.scroll.indicator_duration_ms = Some(10);
        o.repair(&Message::raw("Perfil X"));
        assert_eq!(o.scroll.indicator_duration_ms, Some(1_000));
    }
}
