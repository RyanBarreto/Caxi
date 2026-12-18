//! Turns egui keyboard events into a [`Hotkey`] for the "press the new
//! shortcut" control. The Windows key cannot be captured this way (egui does
//! not report it); the settings window also offers manual text entry.

use caxi_core::{Hotkey, Key};
use eframe::egui::{self, Event};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    Hotkey(Hotkey),
    Cancelled,
}

/// Looks at this frame's events; returns the first complete combination (or Esc).
pub fn from_events(events: &[Event]) -> Option<Captured> {
    for e in events {
        if let Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = e
        {
            if *key == egui::Key::Escape && !modifiers.any() {
                return Some(Captured::Cancelled);
            }
            if let Some(k) = map_key(*key) {
                return Some(Captured::Hotkey(Hotkey {
                    ctrl: modifiers.ctrl,
                    alt: modifiers.alt,
                    shift: modifiers.shift,
                    win: false,
                    key: k,
                }));
            }
        }
    }
    None
}

/// For scroll keys: the first plain key pressed (no Ctrl/Alt). Esc is a valid
/// binding here, so cancelling is done with the on-screen button.
pub fn single_key(events: &[Event]) -> Option<Key> {
    for e in events {
        if let Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = e
        {
            if modifiers.ctrl || modifiers.alt {
                continue;
            }
            if *key == egui::Key::Escape {
                return Some(Key::Escape);
            }
            if let Some(k) = map_key(*key) {
                return Some(k);
            }
        }
    }
    None
}

fn map_key(k: egui::Key) -> Option<Key> {
    use egui::Key as E;
    Some(match k {
        E::Space => Key::Space,
        E::Enter => Key::Enter,
        E::Tab => Key::Tab,
        E::Insert => Key::Insert,
        E::Delete => Key::Delete,
        E::Home => Key::Home,
        E::End => Key::End,
        E::PageUp => Key::PageUp,
        E::PageDown => Key::PageDown,
        E::ArrowUp => Key::Up,
        E::ArrowDown => Key::Down,
        E::ArrowLeft => Key::Left,
        E::ArrowRight => Key::Right,
        other => {
            // Letters, digits and F1..F24 are named "A", "5", "F7"...
            let name = other.name();
            return name
                .parse::<Key>()
                .ok()
                .filter(|k| matches!(k, Key::Char(_) | Key::F(_)));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn mods(ctrl: bool, alt: bool, shift: bool) -> egui::Modifiers {
        egui::Modifiers {
            ctrl,
            alt,
            shift,
            command: ctrl,
            ..Default::default()
        }
    }

    #[test]
    fn captures_ctrl_alt_f() {
        let got = from_events(&[key(egui::Key::F, mods(true, true, false))]);
        assert_eq!(got, Some(Captured::Hotkey(Hotkey::DEFAULT)));
    }

    #[test]
    fn captures_ctrl_shift_space_and_function_keys_and_digits() {
        let got = from_events(&[key(egui::Key::Space, mods(true, false, true))]).unwrap();
        assert_eq!(got, Captured::Hotkey("Ctrl+Shift+Space".parse().unwrap()));
        let got = from_events(&[key(egui::Key::F9, mods(false, true, false))]).unwrap();
        assert_eq!(got, Captured::Hotkey("Alt+F9".parse().unwrap()));
        let got = from_events(&[key(egui::Key::Num5, mods(true, false, false))]).unwrap();
        assert_eq!(got, Captured::Hotkey("Ctrl+5".parse().unwrap()));
    }

    #[test]
    fn escape_cancels_but_ctrl_escape_is_not_a_cancel() {
        assert_eq!(
            from_events(&[key(egui::Key::Escape, egui::Modifiers::NONE)]),
            Some(Captured::Cancelled)
        );
        assert_eq!(
            from_events(&[key(egui::Key::Escape, mods(true, false, false))]),
            None
        );
    }

    #[test]
    fn single_key_accepts_letters_digits_escape_but_not_chords() {
        let n = egui::Modifiers::NONE;
        assert_eq!(single_key(&[key(egui::Key::J, n)]), Some(Key::Char('J')));
        assert_eq!(single_key(&[key(egui::Key::Num2, n)]), Some(Key::Char('2')));
        assert_eq!(single_key(&[key(egui::Key::Escape, n)]), Some(Key::Escape));
        assert_eq!(
            single_key(&[key(egui::Key::J, mods(true, false, false))]),
            None
        );
    }

    #[test]
    fn ignores_releases_repeats_and_unmappable_keys() {
        let release = Event::Key {
            key: egui::Key::F,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: mods(true, true, false),
        };
        assert_eq!(from_events(&[release]), None);
        assert_eq!(
            from_events(&[key(egui::Key::Backspace, mods(true, false, false))]),
            None
        );
    }
}
