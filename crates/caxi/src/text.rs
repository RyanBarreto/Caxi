//! Messages about shortcuts and label letters. The wording lives in the
//! catalogs of `caxi-core` (see `docs/TRANSLATING.md`).

use caxi_core::{AlphabetError, Hotkey, HotkeyError, Message, RightClickKey};

/// The shortcut as the user's keyboard prints it.
pub fn hotkey(h: &Hotkey) -> String {
    #[cfg(windows)]
    return h.label(caxi_windows::layout::key_char);
    #[cfg(not(windows))]
    h.label(|_| None)
}

/// What the user typed in the shortcut box: a name ("Ctrl+Alt+F", "LShift")
/// or a symbol of the active layout (";", "Ctrl++"). `layout` says which key
/// press types a character.
pub fn parse_typed(
    typed: &str,
    layout: impl Fn(char) -> Option<Hotkey>,
) -> Result<Hotkey, HotkeyError> {
    let typed = typed.trim();
    let mut chars = typed.chars();
    let Some(last) = chars.next_back() else {
        return Err(HotkeyError::Empty);
    };
    let before = chars.as_str();
    let symbol = !last.is_ascii_alphanumeric();
    if symbol && before.is_empty() {
        return layout(last).ok_or_else(|| HotkeyError::UnknownKey(typed.into()));
    }
    if symbol && before.ends_with('+') {
        let key = layout(last).ok_or_else(|| HotkeyError::UnknownKey(last.into()))?;
        // "A" holds the place of the key while the modifiers are parsed.
        let mods: Hotkey = format!("{before}A").parse()?;
        return Ok(Hotkey {
            shift: mods.shift || key.shift,
            altgr: mods.altgr || key.altgr,
            key: key.key,
            ..mods
        });
    }
    typed.parse()
}

/// The right-button key described by a captured shortcut: one key only.
pub fn right_click_key(h: &Hotkey) -> Result<RightClickKey, Message> {
    if h.has_modifier() {
        return Err(Message::new("right_click.single_key"));
    }
    let key = RightClickKey(Some(h.key));
    key.validate().map_err(|e| e.message())?;
    Ok(key)
}

/// What the user typed in the right-button box. A lone character means the key
/// that prints it, whatever Shift or AltGr it takes to type.
pub fn parse_typed_key(
    typed: &str,
    layout: impl Fn(char) -> Option<Hotkey>,
) -> Result<RightClickKey, Message> {
    let symbol = typed.trim().chars().count() == 1;
    let mut h = parse_typed(typed, layout).map_err(|e| e.message())?;
    if symbol {
        h = Hotkey::single(h.key);
    }
    right_click_key(&h)
}

pub fn hotkey_error(e: &HotkeyError) -> Message {
    e.message()
}

pub fn alphabet_error(e: &AlphabetError) -> Message {
    e.message()
}

pub fn hotkey_in_use(h: &Hotkey) -> Message {
    Message::new("hotkey.in_use").arg("hotkey", hotkey(h))
}

pub fn hotkey_failed(h: &Hotkey, reason: Message) -> Message {
    Message::new("hotkey.failed")
        .arg("hotkey", hotkey(h))
        .msg("reason", reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use caxi_core::Language;

    fn assert_translated(m: Message) {
        for l in Language::all() {
            let text = m.render(l);
            assert!(!text.is_empty() && text != m.key(), "{}", m.key());
        }
    }

    /// US layout, for the characters used below.
    fn us(c: char) -> Option<Hotkey> {
        let text = match c {
            ';' => "Oem1",
            ':' => "Shift+Oem1",
            '+' => "Shift+OemPlus",
            '!' => "Shift+1",
            '\\' => "Oem5",
            '-' => "OemMinus",
            '=' => "OemPlus",
            _ => return None,
        };
        text.parse().ok()
    }

    #[test]
    fn typed_symbols_become_the_key_press_that_makes_them() {
        for (typed, stored) in [
            (";", "Oem1"),
            (":", "Shift+Oem1"),
            ("+", "Shift+OemPlus"),
            ("!", "Shift+1"),
            ("\\", "Oem5"),
            ("-", "OemMinus"),
            ("=", "OemPlus"),
            ("Ctrl++", "Ctrl+Shift+OemPlus"),
            ("Ctrl+-", "Ctrl+OemMinus"),
            ("Ctrl+Alt+F", "Ctrl+Alt+F"),
            ("z", "Z"),
        ] {
            let h = parse_typed(typed, us).unwrap();
            assert_eq!(h.to_string(), stored, "{typed}");
            // What is saved loads back to the same shortcut.
            assert_eq!(stored.parse::<Hotkey>(), Ok(h), "{typed}");
        }
        assert!(parse_typed("€", us).is_err());
        assert!(parse_typed("", us).is_err());
    }

    #[test]
    fn the_right_button_takes_one_key() {
        for (typed, stored) in [
            ("rctrl", "RCtrl"),
            ("F4", "F4"),
            ("q", "Q"),
            (";", "Oem1"),
            (":", "Oem1"),
            ("CapsLock", "CapsLock"),
        ] {
            assert_eq!(
                parse_typed_key(typed, us).unwrap().to_string(),
                stored,
                "{typed}"
            );
        }
        for bad in ["Ctrl+A", "Shift+F5", "Esc", "Backspace", "Pause", "", "Win"] {
            assert_translated(parse_typed_key(bad, us).unwrap_err());
        }
    }

    #[test]
    fn every_error_has_a_message() {
        for e in [
            HotkeyError::Empty,
            HotkeyError::MissingKey,
            HotkeyError::MultipleKeys,
            HotkeyError::UnknownKey("x".into()),
            HotkeyError::Unsupported("Ctrl+NumEnter".into()),
            HotkeyError::ShiftOnly,
            HotkeyError::Reserved("Alt+F4".into()),
        ] {
            assert_translated(hotkey_error(&e));
        }
        for e in [
            AlphabetError::Empty,
            AlphabetError::TooShort { min: 4 },
            AlphabetError::TooLong { max: 36 },
            AlphabetError::InvalidChar('ç'),
            AlphabetError::Duplicate('a'),
        ] {
            assert_translated(alphabet_error(&e));
        }
    }
}
