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

/// Recognises Ctrl, Alt or Shift pressed and released on its own. Kept
/// between frames while a shortcut is being captured.
#[derive(Debug, Default, Clone)]
pub struct ModifierTap {
    held: Option<Key>,
    spoiled: bool,
}

impl ModifierTap {
    /// Feeds this frame's events. A lone modifier is reported on release;
    /// anything combined with it is left to [`from_events`].
    pub fn feed(&mut self, events: &[Event]) -> Option<Captured> {
        for e in events {
            match e {
                Event::ModifiersChanged(m) => {
                    let down: Vec<Key> = [
                        (m.ctrl, Key::Ctrl),
                        (m.alt, Key::Alt),
                        (m.shift, Key::Shift),
                    ]
                    .into_iter()
                    .filter_map(|(on, k)| on.then_some(k))
                    .collect();
                    match down[..] {
                        [] => {
                            let tap = std::mem::take(self);
                            if let (Some(key), false) = (tap.held, tap.spoiled) {
                                return Some(Captured::Hotkey(Hotkey {
                                    ctrl: false,
                                    alt: false,
                                    shift: false,
                                    win: false,
                                    key,
                                }));
                            }
                        }
                        [key] if self.held.is_none_or(|h| h == key) => self.held = Some(key),
                        _ => self.spoiled = true,
                    }
                }
                Event::Key { .. }
                | Event::Copy
                | Event::Cut
                | Event::Paste(_)
                | Event::PointerButton { .. }
                | Event::MouseWheel { .. }
                | Event::WindowFocused(false) => self.spoiled = self.held.is_some(),
                _ => {}
            }
        }
        None
    }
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

    fn changed(ctrl: bool, alt: bool, shift: bool) -> Event {
        Event::ModifiersChanged(mods(ctrl, alt, shift))
    }

    fn lone(s: &str) -> Option<Captured> {
        Some(Captured::Hotkey(s.parse().unwrap()))
    }

    #[test]
    fn a_modifier_is_captured_on_release_across_frames() {
        for (down, name) in [
            (changed(true, false, false), "Ctrl"),
            (changed(false, true, false), "Alt"),
            (changed(false, false, true), "Shift"),
        ] {
            let mut tap = ModifierTap::default();
            assert_eq!(tap.feed(&[down]), None);
            assert_eq!(tap.feed(&[changed(false, false, false)]), lone(name));
        }
    }

    #[test]
    fn a_combination_or_interruption_is_not_a_lone_modifier() {
        let up = changed(false, false, false);
        let ctrl = changed(true, false, false);
        for middle in [
            key(egui::Key::F, mods(true, false, false)),
            changed(true, false, true),
            Event::Copy,
            Event::WindowFocused(false),
        ] {
            let mut tap = ModifierTap::default();
            let events = [ctrl.clone(), middle, ctrl.clone(), up.clone()];
            assert_eq!(tap.feed(&events), None);
            // The next clean tap works again.
            assert_eq!(tap.feed(&[ctrl.clone(), up.clone()]), lone("Ctrl"));
        }
    }

    #[test]
    fn a_single_letter_is_captured_directly() {
        assert_eq!(
            from_events(&[key(egui::Key::Z, egui::Modifiers::NONE)]),
            lone("Z")
        );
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
