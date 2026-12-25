//! Platform-independent description of a global hotkey (a combination or a
//! single key), plus parsing,
//! formatting and validation. Platform crates translate [`Hotkey`] into
//! native key codes.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The main key of a hotkey. `Ctrl`, `Alt` and `Shift` are only valid as a
/// shortcut on their own (tap), never together with other modifiers.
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
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Ctrl,
    Alt,
    Shift,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Char(c) => write!(f, "{c}"),
            Key::F(n) => write!(f, "F{n}"),
            Key::Space => f.write_str("Space"),
            Key::Enter => f.write_str("Enter"),
            Key::Tab => f.write_str("Tab"),
            Key::Escape => f.write_str("Esc"),
            Key::Insert => f.write_str("Insert"),
            Key::Delete => f.write_str("Delete"),
            Key::Home => f.write_str("Home"),
            Key::End => f.write_str("End"),
            Key::PageUp => f.write_str("PageUp"),
            Key::PageDown => f.write_str("PageDown"),
            Key::Up => f.write_str("Up"),
            Key::Down => f.write_str("Down"),
            Key::Left => f.write_str("Left"),
            Key::Right => f.write_str("Right"),
            Key::Ctrl => f.write_str("Ctrl"),
            Key::Alt => f.write_str("Alt"),
            Key::Shift => f.write_str("Shift"),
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
        Ok(match l.as_str() {
            "space" => Key::Space,
            "enter" | "return" => Key::Enter,
            "tab" => Key::Tab,
            "esc" | "escape" => Key::Escape,
            "insert" | "ins" => Key::Insert,
            "delete" | "del" => Key::Delete,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" | "pgup" => Key::PageUp,
            "pagedown" | "pgdn" => Key::PageDown,
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "ctrl" | "control" => Key::Ctrl,
            "alt" => Key::Alt,
            "shift" => Key::Shift,
            _ => return Err(HotkeyError::UnknownKey(s.trim().to_string())),
        })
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
    /// A key that Windows or Caxi needs on its own (Space, Enter, Tab, Esc,
    /// Delete, the arrows).
    NotAllowedAlone(String),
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
            HotkeyError::NotAllowedAlone(k) => write!(f, "{k} cannot be used on its own"),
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
    pub key: Key,
}

impl Hotkey {
    pub const DEFAULT: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        key: Key::Char('F'),
    };

    pub const DEFAULT_TASKBAR: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        key: Key::Char('T'),
    };

    pub const DEFAULT_SCROLL: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        win: false,
        key: Key::Char('S'),
    };

    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    /// Ctrl, Alt or Shift tapped on its own.
    pub fn is_modifier_tap(&self) -> bool {
        !self.has_modifier() && matches!(self.key, Key::Ctrl | Key::Alt | Key::Shift)
    }

    /// True for single keys that could interfere with typing. They are never
    /// given to `RegisterHotKey`: the platform watches them with a keyboard
    /// hook and keeps them away from Caxi while a text field has the focus.
    ///
    /// F1-F11 and F13-F24 type nothing, so they are registered normally. F12
    /// is reserved by Windows for debuggers in `RegisterHotKey`.
    pub fn needs_typing_protection(&self) -> bool {
        !self.has_modifier() && !matches!(self.key, Key::F(n) if n != 12)
    }

    /// Checks that the shortcut is safe to use as a global hotkey.
    pub fn validate(&self) -> Result<(), HotkeyError> {
        let only_shift = self.shift && !self.ctrl && !self.alt && !self.win;
        if !self.has_modifier() {
            return match self.key {
                Key::Char(_)
                | Key::F(_)
                | Key::Insert
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Ctrl
                | Key::Alt
                | Key::Shift => Ok(()),
                _ => Err(HotkeyError::NotAllowedAlone(self.key.to_string())),
            };
        }
        // "Ctrl+Shift": two modifiers and no main key.
        if matches!(self.key, Key::Ctrl | Key::Alt | Key::Shift) {
            return Err(HotkeyError::MissingKey);
        }
        if only_shift && !matches!(self.key, Key::F(_)) {
            return Err(HotkeyError::ShiftOnly);
        }
        const RESERVED: &[&str] = &[
            "Ctrl+Alt+Delete",
            "Alt+F4",
            "Alt+Tab",
            "Alt+Space",
            "Win+L",
            "Win+D",
            "Win+E",
            "Win+R",
            "Win+Tab",
        ];
        let text = self.to_string();
        if RESERVED.contains(&text.as_str()) {
            return Err(HotkeyError::Reserved(text));
        }
        Ok(())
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
        if let Ok(key @ (Key::Ctrl | Key::Alt | Key::Shift)) = s.parse::<Key>() {
            return Ok(Hotkey {
                ctrl: false,
                alt: false,
                shift: false,
                win: false,
                key,
            });
        }
        let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
        let mut key: Option<Key> = None;
        for token in s.split('+') {
            match token.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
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
            HotkeyError::NotAllowedAlone(k) => Message::new("hotkey.not_alone").arg("key", k),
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
        assert!(matches!(
            Hotkey::parse_valid("Space"),
            Err(HotkeyError::NotAllowedAlone(_))
        ));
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
    fn keys_windows_needs_stay_unavailable_alone() {
        for s in [
            "Space", "Enter", "Tab", "Esc", "Delete", "Up", "Down", "Left", "Right",
        ] {
            assert!(
                matches!(Hotkey::parse_valid(s), Err(HotkeyError::NotAllowedAlone(_))),
                "{s}"
            );
        }
        for s in ["Win", "Ctrl+Shift", "Ctrl+Alt"] {
            assert_eq!(Hotkey::parse_valid(s), Err(HotkeyError::MissingKey), "{s}");
        }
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
