//! Messages about shortcuts and label letters. The wording lives in the
//! catalogs of `caxi-core` (see `docs/TRANSLATING.md`).

use caxi_core::{AlphabetError, Hotkey, HotkeyError, Message};

pub fn hotkey_error(e: &HotkeyError) -> Message {
    e.message()
}

pub fn alphabet_error(e: &AlphabetError) -> Message {
    e.message()
}

pub fn hotkey_in_use(h: &Hotkey) -> Message {
    Message::new("hotkey.in_use").arg("hotkey", h)
}

pub fn hotkey_failed(h: &Hotkey, reason: Message) -> Message {
    Message::new("hotkey.failed")
        .arg("hotkey", h)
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

    #[test]
    fn every_error_has_a_message() {
        for e in [
            HotkeyError::Empty,
            HotkeyError::MissingKey,
            HotkeyError::MultipleKeys,
            HotkeyError::UnknownKey("x".into()),
            HotkeyError::NotAllowedAlone("Tab".into()),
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
