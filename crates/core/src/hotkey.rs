//! Platform-independent description of a global hotkey (a combination or a
//! single key), plus parsing,
//! formatting and validation. Platform crates translate [`Hotkey`] into
//! native key codes.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Layout-dependent keys (`VK_OEM_*` and the two Brazilian extras): virtual-key
/// code and the name written to the configuration. The names never contain
/// `+` or other symbols, so a shortcut always parses without ambiguity. What
/// is printed on the key depends on the active layout (see [`Hotkey::label`]).
pub const OEM_KEYS: &[(u8, &str)] = &[
    (0xBA, "Oem1"),
    (0xBB, "OemPlus"),
    (0xBC, "OemComma"),
    (0xBD, "OemMinus"),
    (0xBE, "OemPeriod"),
    (0xBF, "Oem2"),
    (0xC0, "Oem3"),
    (0xC1, "AbntC1"),
    (0xC2, "AbntC2"),
    (0xDB, "Oem4"),
    (0xDC, "Oem5"),
    (0xDD, "Oem6"),
    (0xDE, "Oem7"),
    (0xDF, "Oem8"),
    (0xE2, "Oem102"),
];

/// Keys with a fixed name: variant, configuration name, accepted aliases.
const NAMED: &[(Key, &str, &[&str])] = &[
    (Key::Space, "Space", &[]),
    (Key::Enter, "Enter", &["return"]),
    (Key::Tab, "Tab", &[]),
    (Key::Escape, "Esc", &["escape"]),
    (Key::Backspace, "Backspace", &[]),
    (Key::Insert, "Insert", &["ins"]),
    (Key::Delete, "Delete", &["del"]),
    (Key::Home, "Home", &[]),
    (Key::End, "End", &[]),
    (Key::PageUp, "PageUp", &["pgup"]),
    (Key::PageDown, "PageDown", &["pgdn"]),
    (Key::Up, "Up", &[]),
    (Key::Down, "Down", &[]),
    (Key::Left, "Left", &[]),
    (Key::Right, "Right", &[]),
    (Key::CapsLock, "CapsLock", &["caps"]),
    (Key::NumLock, "NumLock", &[]),
    (Key::ScrollLock, "ScrollLock", &[]),
    (Key::Pause, "Pause", &["break"]),
    (Key::NumAdd, "NumAdd", &[]),
    (Key::NumSubtract, "NumSubtract", &[]),
    (Key::NumMultiply, "NumMultiply", &[]),
    (Key::NumDivide, "NumDivide", &[]),
    (Key::NumDecimal, "NumDecimal", &[]),
    (Key::NumEnter, "NumEnter", &[]),
    (Key::Ctrl, "Ctrl", &["control"]),
    (Key::LCtrl, "LCtrl", &[]),
    (Key::RCtrl, "RCtrl", &[]),
    (Key::Alt, "Alt", &[]),
    (Key::LAlt, "LAlt", &[]),
    (Key::RAlt, "RAlt", &["altgr"]),
    (Key::Shift, "Shift", &[]),
    (Key::LShift, "LShift", &[]),
    (Key::RShift, "RShift", &[]),
];

/// The main key of a hotkey. Ctrl, Alt and Shift (either side or a specific
/// one) are only valid as a shortcut on their own (tap), never with others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Key {
    /// `A`-`Z` (stored uppercase) or `0`-`9`.
    Char(char),
    /// Function key, 1..=24.
    F(u8),
    Space,
    Enter,
    Tab,
    Escape,
    Insert,
    Delete,
    Backspace,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    CapsLock,
    NumLock,
    ScrollLock,
    Pause,
    /// Numeric keypad digit, 0..=9 (with Num Lock on).
    Num(u8),
    NumAdd,
    NumSubtract,
    NumMultiply,
    NumDivide,
    NumDecimal,
    NumEnter,
    /// A layout-dependent key, by virtual-key code (one of [`OEM_KEYS`]).
    Oem(u8),
    Ctrl,
    LCtrl,
    RCtrl,
    Alt,
    LAlt,
    RAlt,
    Shift,
    LShift,
    RShift,
}

impl Key {
    pub fn is_modifier(self) -> bool {
        self.family() != self || matches!(self, Key::Ctrl | Key::Alt | Key::Shift)
    }

    /// The side-neutral form of a modifier; any other key is itself.
    pub fn family(self) -> Key {
        match self {
            Key::LCtrl | Key::RCtrl => Key::Ctrl,
            Key::LAlt | Key::RAlt => Key::Alt,
            Key::LShift | Key::RShift => Key::Shift,
            k => k,
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Key::Char(c) => write!(f, "{c}"),
            Key::F(n) => write!(f, "F{n}"),
            Key::Num(n) => write!(f, "Num{n}"),
            Key::Oem(vk) => match OEM_KEYS.iter().find(|k| k.0 == vk) {
                Some((_, name)) => f.write_str(name),
                None => write!(f, "Oem?{vk}"),
            },
            key => f.write_str(NAMED.iter().find(|n| n.0 == key).map_or("?", |n| n.1)),
        }
    }
}

impl From<Key> for String {
    fn from(k: Key) -> String {
        k.to_string()
    }
}

impl TryFrom<String> for Key {
    type Error = HotkeyError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl FromStr for Key {
    type Err = HotkeyError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let l = s.trim().to_ascii_lowercase();
        let mut chars = l.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if c.is_ascii_alphanumeric() {
                return Ok(Key::Char(c.to_ascii_uppercase()));
            }
        }
        if let Some(n) = l.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            if (1..=24).contains(&n) {
                return Ok(Key::F(n));
            }
        }
        if let Some(n) = l.strip_prefix("num").and_then(|n| n.parse::<u8>().ok()) {
            if n <= 9 {
                return Ok(Key::Num(n));
            }
        }
        if let Some(k) = OEM_KEYS.iter().find(|k| k.1.eq_ignore_ascii_case(&l)) {
            return Ok(Key::Oem(k.0));
        }
        NAMED
            .iter()
            .find(|(_, name, aliases)| {
                name.eq_ignore_ascii_case(&l) || aliases.contains(&l.as_str())
            })
            .map(|n| n.0)
            .ok_or_else(|| HotkeyError::UnknownKey(s.trim().to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyError {
    Empty,
    /// No non-modifier key (e.g. just "Ctrl+Alt").
    MissingKey,
    /// More than one non-modifier key (e.g. "Ctrl+A+B").
    MultipleKeys,
    UnknownKey(String),
    /// A combination that Windows cannot report to Caxi as written.
    Unsupported(String),
    /// Shift alone does not make a safe hotkey (it only produces capitals).
    ShiftOnly,
    /// Combination reserved by Windows or by common behaviour.
    Reserved(String),
}

impl fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HotkeyError::Empty => f.write_str("empty hotkey"),
            HotkeyError::MissingKey => f.write_str("missing main key"),
            HotkeyError::MultipleKeys => f.write_str("more than one main key"),
            HotkeyError::UnknownKey(k) => write!(f, "unknown key '{k}'"),
            HotkeyError::Unsupported(h) => write!(f, "{h} cannot be used as a shortcut"),
            HotkeyError::ShiftOnly => f.write_str("Shift alone is not enough"),
            HotkeyError::Reserved(h) => write!(f, "{h} is reserved by the system"),
        }
    }
}

impl std::error::Error for HotkeyError {}

/// A modifier combination plus one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// The right Alt of layouts that use it to type characters. Kept apart
    /// from Ctrl+Alt, and only ever watched by the keyboard hook.
    pub altgr: bool,
    pub key: Key,
}

impl Hotkey {
    pub const DEFAULT: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        altgr: false,
        key: Key::Char('F'),
    };

    pub const DEFAULT_TASKBAR: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        altgr: false,
        key: Key::Char('T'),
    };

    pub const DEFAULT_SCROLL: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        altgr: false,
        key: Key::Char('S'),
    };

    /// A shortcut made of one key and nothing else.
    pub const fn single(key: Key) -> Hotkey {
        Hotkey {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            altgr: false,
            key,
        }
    }

    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win || self.altgr
    }

    /// Ctrl, Alt or Shift tapped on its own.
    pub fn is_modifier_tap(&self) -> bool {
        !self.has_modifier() && self.key.is_modifier()
    }

    /// True for shortcuts that could interfere with typing: one key, Shift
    /// plus a key, or AltGr plus a key. They are never given to
    /// `RegisterHotKey`: the platform watches them with a keyboard hook and
    /// keeps them away from Caxi while a text field has the focus.
    ///
    /// F1-F11 and F13-F24 (with or without Shift) type nothing, so they are
    /// registered normally. F12 is reserved by Windows for debuggers in
    /// `RegisterHotKey`.
    pub fn needs_typing_protection(&self) -> bool {
        if self.ctrl || self.alt || self.win {
            return false;
        }
        self.altgr || !matches!(self.key, Key::F(n) if n != 12)
    }

    /// Whether both shortcuts would react to the same key press ("Ctrl" and
    /// "LCtrl" do).
    pub fn overlaps(&self, other: &Hotkey) -> bool {
        let same_modifiers = Hotkey {
            key: other.key,
            ..*self
        } == *other;
        same_modifiers
            && (self.key == other.key
                || (self.key.family() == other.key.family()
                    && (self.key == self.key.family() || other.key == other.key.family())))
    }

    /// Checks that the shortcut can really be used.
    pub fn validate(&self) -> Result<(), HotkeyError> {
        let text = self.to_string();
        let chord = self.ctrl || self.alt || self.win;
        if self.key.is_modifier() {
            // "Ctrl+Shift": two modifiers and no main key.
            return if self.has_modifier() {
                Err(HotkeyError::MissingKey)
            } else {
                Ok(())
            };
        }
        if self.altgr {
            return if chord || self.shift && matches!(self.key, Key::Char('A'..='Z')) {
                Err(HotkeyError::Unsupported(text))
            } else {
                Ok(())
            };
        }
        if !chord {
            // Shift is accepted where it makes a different symbol, or with a
            // function key. Shift+letter and Shift+Home belong to typing.
            let symbol = matches!(self.key, Key::Char('0'..='9') | Key::Oem(_) | Key::F(_));
            return if self.shift && !symbol {
                Err(HotkeyError::ShiftOnly)
            } else {
                Ok(())
            };
        }
        // `RegisterHotKey` cannot tell the keypad Enter from the main one.
        if self.key == Key::NumEnter {
            return Err(HotkeyError::Unsupported(text));
        }
        const RESERVED: &[&str] = &[
            "Ctrl+Alt+Delete",
            "Ctrl+Shift+Esc",
            "Ctrl+Esc",
            "Alt+Esc",
            "Alt+F4",
            "Alt+Tab",
            "Alt+Space",
            "Win+L",
            "Win+D",
            "Win+E",
            "Win+R",
            "Win+Tab",
        ];
        if RESERVED.contains(&text.as_str()) {
            return Err(HotkeyError::Reserved(text));
        }
        Ok(())
    }

    /// Translation key of the caution to show under a shortcut, if any.
    pub fn caution(&self) -> Option<&'static str> {
        if !self.needs_typing_protection() {
            return None;
        }
        Some(match self.key {
            Key::CapsLock | Key::NumLock | Key::ScrollLock => "hotkey.warn_toggle",
            Key::Space
            | Key::Enter
            | Key::Tab
            | Key::Escape
            | Key::Backspace
            | Key::Delete
            | Key::Up
            | Key::Down
            | Key::Left
            | Key::Right
            | Key::NumEnter => "hotkey.warn_essential",
            Key::RAlt => "hotkey.warn_ralt",
            Key::Shift | Key::LShift | Key::RShift => "hotkey.warn_shift",
            Key::Num(_) | Key::NumDecimal => "hotkey.warn_numlock",
            _ => return None,
        })
    }

    /// The name shown to the user, in the interface language. `layout` gives
    /// the character the active keyboard layout prints on a virtual key.
    pub fn label(&self, layout: impl Fn(u8) -> Option<char>) -> String {
        let mut out = String::new();
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.win, "Win+"),
            (self.altgr, "AltGr+"),
        ] {
            if on {
                out.push_str(name);
            }
        }
        let named = |key| crate::i18n::tr(key).to_string();
        out.push_str(&match self.key {
            Key::Oem(vk) => layout(vk)
                .filter(|c| !c.is_control() && !c.is_whitespace())
                .map_or_else(|| self.key.to_string(), |c| c.to_uppercase().collect()),
            Key::Num(n) => format!("{} {n}", named("key.numpad")),
            Key::NumAdd => format!("{} +", named("key.numpad")),
            Key::NumSubtract => format!("{} -", named("key.numpad")),
            Key::NumMultiply => format!("{} *", named("key.numpad")),
            Key::NumDivide => format!("{} /", named("key.numpad")),
            Key::NumDecimal => format!("{} {}", named("key.numpad"), named("key.decimal")),
            Key::NumEnter => format!("{} Enter", named("key.numpad")),
            Key::LCtrl => named("key.lctrl"),
            Key::RCtrl => named("key.rctrl"),
            Key::LAlt => named("key.lalt"),
            Key::RAlt => named("key.ralt"),
            Key::LShift => named("key.lshift"),
            Key::RShift => named("key.rshift"),
            Key::Space => named("key.space"),
            Key::Up => named("key.up"),
            Key::Down => named("key.down"),
            Key::Left => named("key.left"),
            Key::Right => named("key.right"),
            key => key.to_string(),
        });
        out
    }

    /// True for Ctrl+Alt+<character>. On layouts that use AltGr (including
    /// Brazilian ABNT2) Windows treats AltGr as Ctrl+Alt, so registering such
    /// a hotkey can steal characters the user types with AltGr.
    pub fn may_conflict_with_altgr(&self) -> bool {
        self.ctrl && self.alt && !self.win && matches!(self.key, Key::Char(_))
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        if self.win {
            f.write_str("Win+")?;
        }
        if self.altgr {
            f.write_str("AltGr+")?;
        }
        write!(f, "{}", self.key)
    }
}

impl FromStr for Hotkey {
    type Err = HotkeyError;

    /// Parses e.g. `"Ctrl+Alt+F"`, `"ctrl + shift + space"`. Does not call
    /// [`Hotkey::validate`]; use [`Hotkey::parse_valid`] for that.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.trim().is_empty() {
            return Err(HotkeyError::Empty);
        }
        // A lone modifier is a shortcut of its own.
        if let Ok(key) = s.parse::<Key>() {
            if key.is_modifier() {
                return Ok(Hotkey::single(key));
            }
        }
        let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
        let mut altgr = false;
        let mut key: Option<Key> = None;
        for token in s.split('+') {
            match token.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "altgr" => altgr = true,
                "win" | "windows" | "super" | "meta" => win = true,
                "" => return Err(HotkeyError::MissingKey),
                other => {
                    if key.is_some() {
                        return Err(HotkeyError::MultipleKeys);
                    }
                    key = Some(other.parse()?);
                }
            }
        }
        let key = key.ok_or(HotkeyError::MissingKey)?;
        Ok(Hotkey {
            ctrl,
            alt,
            shift,
            win,
            altgr,
            key,
        })
    }
}

impl Hotkey {
    pub fn parse_valid(s: &str) -> Result<Self, HotkeyError> {
        let h: Hotkey = s.parse()?;
        h.validate()?;
        Ok(h)
    }
}

impl From<Hotkey> for String {
    fn from(h: Hotkey) -> String {
        h.to_string()
    }
}

impl TryFrom<String> for Hotkey {
    type Error = HotkeyError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl HotkeyError {
    /// The explanation shown to the user.
    pub fn message(&self) -> crate::Message {
        use crate::Message;
        match self {
            HotkeyError::Empty => Message::new("hotkey.empty"),
            HotkeyError::MissingKey => Message::new("hotkey.missing_key"),
            HotkeyError::MultipleKeys => Message::new("hotkey.multiple_keys"),
            HotkeyError::UnknownKey(k) => Message::new("hotkey.unknown_key").arg("key", k),
            HotkeyError::Unsupported(h) => Message::new("hotkey.unsupported").arg("hotkey", h),
            HotkeyError::ShiftOnly => Message::new("hotkey.shift_only"),
            HotkeyError::Reserved(h) => Message::new("hotkey.reserved").arg("hotkey", h),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_canonically() {
        let h: Hotkey = "ctrl + alt + f".parse().unwrap();
        assert_eq!(h, Hotkey::DEFAULT);
        assert_eq!(h.to_string(), "Ctrl+Alt+F");
        assert_eq!(
            "Shift+Control+Space".parse::<Hotkey>().unwrap().to_string(),
            "Ctrl+Shift+Space"
        );
        assert_eq!("win+f12".parse::<Hotkey>().unwrap().to_string(), "Win+F12");
    }

    #[test]
    fn roundtrips_through_text() {
        for s in [
            "Ctrl+Alt+F",
            "Ctrl+Shift+Space",
            "Alt+PageUp",
            "Ctrl+1",
            "F13",
        ] {
            let h: Hotkey = s.parse().unwrap();
            assert_eq!(h.to_string().parse::<Hotkey>().unwrap(), h);
        }
    }

    #[test]
    fn rejects_malformed_input() {
        assert_eq!("".parse::<Hotkey>(), Err(HotkeyError::Empty));
        assert_eq!("Ctrl+Alt".parse::<Hotkey>(), Err(HotkeyError::MissingKey));
        assert_eq!("Ctrl+A+B".parse::<Hotkey>(), Err(HotkeyError::MultipleKeys));
        assert_eq!("Ctrl++A".parse::<Hotkey>(), Err(HotkeyError::MissingKey));
        assert!(matches!(
            "Ctrl+Banana".parse::<Hotkey>(),
            Err(HotkeyError::UnknownKey(_))
        ));
        assert!(matches!(
            "Ctrl+F25".parse::<Hotkey>(),
            Err(HotkeyError::UnknownKey(_))
        ));
    }

    #[test]
    fn validation_rules() {
        assert!(Hotkey::parse_valid("Ctrl+Alt+F").is_ok());
        assert!(Hotkey::parse_valid("Ctrl+Shift+Space").is_ok());
        assert!(Hotkey::parse_valid("Shift+F5").is_ok());
        assert!(Hotkey::parse_valid("F14").is_ok());
        assert!(Hotkey::parse_valid("Space").is_ok());
        assert_eq!(Hotkey::parse_valid("Shift+A"), Err(HotkeyError::ShiftOnly));
        assert!(matches!(
            Hotkey::parse_valid("Alt+F4"),
            Err(HotkeyError::Reserved(_))
        ));
        assert!(matches!(
            Hotkey::parse_valid("Ctrl+Alt+Delete"),
            Err(HotkeyError::Reserved(_))
        ));
        assert!(matches!(
            Hotkey::parse_valid("Win+L"),
            Err(HotkeyError::Reserved(_))
        ));
    }

    #[test]
    fn accepts_every_requested_single_key() {
        let mut all: Vec<String> = ('A'..='Z').chain('0'..='9').map(String::from).collect();
        all.extend((1..=24).map(|n| format!("F{n}")));
        for k in [
            "Ctrl", "Alt", "Shift", "Insert", "Home", "End", "PageUp", "PageDown",
        ] {
            all.push(k.to_string());
        }
        for s in &all {
            let h = Hotkey::parse_valid(s).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(!h.has_modifier(), "{s}");
            assert_eq!(&h.to_string(), s);
            assert_eq!(h.to_string().parse::<Hotkey>().unwrap(), h);
        }
    }

    #[test]
    fn essential_keys_are_allowed_alone_with_a_caution() {
        // 2.0.7 refused these; 2.0.8 accepts them and warns.
        for s in [
            "Space",
            "Enter",
            "Tab",
            "Esc",
            "Backspace",
            "Delete",
            "Up",
            "Down",
            "Left",
            "Right",
        ] {
            let h = Hotkey::parse_valid(s).unwrap();
            assert_eq!(h.caution(), Some("hotkey.warn_essential"), "{s}");
        }
        for s in ["Win", "Ctrl+Shift", "Ctrl+Alt", "Ctrl+LShift"] {
            assert!(Hotkey::parse_valid(s).is_err(), "{s}");
        }
    }

    #[test]
    fn every_new_key_is_valid_alone_and_round_trips() {
        let mut all: Vec<Key> = NAMED.iter().map(|n| n.0).collect();
        all.extend(OEM_KEYS.iter().map(|k| Key::Oem(k.0)));
        all.extend((0..=9).map(Key::Num));
        all.extend(('A'..='Z').chain('0'..='9').map(Key::Char));
        all.extend((1..=24).map(Key::F));
        for key in all {
            let h = Hotkey::single(key);
            h.validate().unwrap_or_else(|e| panic!("{key:?}: {e}"));
            assert_eq!(h.to_string().parse::<Hotkey>(), Ok(h), "{key:?}");
            assert!(!h.to_string().contains('+'), "{key:?}");
        }
    }

    #[test]
    fn shift_and_altgr_make_their_own_shortcuts() {
        for s in ["Shift+1", "Shift+Oem2", "AltGr+Q", "AltGr+4", "Shift+F5"] {
            let h = Hotkey::parse_valid(s).unwrap();
            assert_eq!(h.to_string(), s);
        }
        for s in ["Shift+A", "Shift+Home", "Shift+CapsLock"] {
            assert_eq!(Hotkey::parse_valid(s), Err(HotkeyError::ShiftOnly), "{s}");
        }
        for s in ["Ctrl+NumEnter", "Ctrl+AltGr+Q"] {
            assert!(
                matches!(Hotkey::parse_valid(s), Err(HotkeyError::Unsupported(_))),
                "{s}"
            );
        }
    }

    #[test]
    fn a_generic_modifier_overlaps_its_sides() {
        let h = |s: &str| s.parse::<Hotkey>().unwrap();
        assert!(h("Ctrl").overlaps(&h("LCtrl")));
        assert!(h("RShift").overlaps(&h("Shift")));
        assert!(!h("LCtrl").overlaps(&h("RCtrl")));
        assert!(!h("Ctrl").overlaps(&h("Alt")));
        assert!(!h("1").overlaps(&h("Shift+1")));
        assert!(!h("1").overlaps(&h("Num1")));
        assert!(!h("Enter").overlaps(&h("NumEnter")));
    }

    #[test]
    fn labels_follow_the_keyboard_layout() {
        let abnt2 = |vk| (vk == 0xBA).then_some('ç');
        let us = |vk| (vk == 0xBA).then_some(';');
        let h: Hotkey = "Oem1".parse().unwrap();
        assert_eq!(h.label(abnt2), "Ç");
        assert_eq!(h.label(us), ";");
        assert_eq!(h.label(|_| None), "Oem1");
        let h: Hotkey = "Shift+Oem1".parse().unwrap();
        assert_eq!(h.label(us), "Shift+;");
    }

    #[test]
    fn which_shortcuts_need_typing_protection() {
        for s in [
            "Z", "5", "Ctrl", "Alt", "Shift", "Home", "Insert", "PageDown", "F12",
        ] {
            assert!(
                Hotkey::parse_valid(s).unwrap().needs_typing_protection(),
                "{s}"
            );
        }
        for s in ["F1", "F11", "F13", "F24", "Ctrl+Z", "Alt+Z", "Ctrl+Space"] {
            assert!(
                !Hotkey::parse_valid(s).unwrap().needs_typing_protection(),
                "{s}"
            );
        }
    }

    #[test]
    fn single_and_combined_forms_are_distinct() {
        let z = Hotkey::parse_valid("Z").unwrap();
        let cz = Hotkey::parse_valid("Ctrl+Z").unwrap();
        let csz = Hotkey::parse_valid("Ctrl+Shift+Z").unwrap();
        assert!(z != cz && cz != csz && z != csz);
    }

    #[test]
    fn altgr_warning_only_for_ctrl_alt_characters() {
        assert!(Hotkey::DEFAULT.may_conflict_with_altgr());
        assert!(!Hotkey::parse_valid("Ctrl+Shift+Space")
            .unwrap()
            .may_conflict_with_altgr());
        assert!(!Hotkey::parse_valid("Ctrl+Alt+F5")
            .unwrap()
            .may_conflict_with_altgr());
    }

    #[test]
    fn serde_uses_text_form() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct W {
            h: Hotkey,
        }
        let s = toml::to_string(&W { h: Hotkey::DEFAULT }).unwrap();
        assert_eq!(s.trim(), "h = \"Ctrl+Alt+F\"");
        assert_eq!(toml::from_str::<W>(&s).unwrap().h, Hotkey::DEFAULT);
    }
}
