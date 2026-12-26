//! Turns raw key events into a shortcut while the settings window is waiting
//! for one. Pure, so it is unit-tested on every platform; the hook that feeds
//! it is in `capturehook`.
//!
//! The settings window's own toolkit cannot do this: it does not report
//! Caps Lock, the numeric keypad or the punctuation of every layout, and it
//! turns Ctrl+C, Ctrl+V and Ctrl+X into clipboard commands.

use caxi_core::{Hotkey, Key};

use crate::keymap::{key_from_vk, physical_key};
use caxi_core::single::Physical;

/// A finished capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Captured {
    pub hotkey: Hotkey,
    /// For a lone modifier: the same key restricted to the side pressed.
    pub sided: Option<Hotkey>,
}

#[derive(Debug, Default)]
pub struct CaptureState {
    /// Modifiers (and Win) seen going down and not yet up.
    held: Vec<u32>,
    /// The lone modifier that may still be a tap.
    tap: Option<u32>,
    altgr_ctrl: bool,
}

impl CaptureState {
    fn holds(&self, any_of: &[u32]) -> bool {
        self.held.iter().any(|vk| any_of.contains(vk))
    }

    /// Feeds one key event (`vk` normalised, see `keymap::normalized_vk`).
    pub fn feed(&mut self, vk: u32, scan: u32, down: bool) -> Option<Captured> {
        match physical_key(vk, scan) {
            Physical::AltGrCtrl => {
                self.altgr_ctrl = down;
                None
            }
            Physical::Key if down => self.key(vk),
            Physical::Key => None,
            _ if down => {
                if !self.held.contains(&vk) {
                    self.tap = self.held.is_empty().then_some(vk);
                    self.held.push(vk);
                }
                None
            }
            _ => {
                let was_held = self.held.contains(&vk);
                self.held.retain(|&k| k != vk);
                let tapped = self.tap.take() == Some(vk) && was_held && self.held.is_empty();
                if tapped {
                    self.modifier(vk)
                } else {
                    None
                }
            }
        }
    }

    /// A mouse button or a focus change spoils a pending tap.
    pub fn spoil(&mut self) {
        self.tap = None;
    }

    fn modifier(&self, vk: u32) -> Option<Captured> {
        let (generic, side) = match vk {
            0xA0 => (Key::Shift, Key::LShift),
            0xA1 => (Key::Shift, Key::RShift),
            0xA2 => (Key::Ctrl, Key::LCtrl),
            0xA3 => (Key::Ctrl, Key::RCtrl),
            0xA4 => (Key::Alt, Key::LAlt),
            0xA5 => (Key::Alt, Key::RAlt),
            0x10 => (Key::Shift, Key::Shift),
            0x11 => (Key::Ctrl, Key::Ctrl),
            0x12 => (Key::Alt, Key::Alt),
            _ => return None, // Win is not a shortcut
        };
        // AltGr is not "Alt": it can only be bound as the right Alt itself.
        if side == Key::RAlt && self.altgr_ctrl {
            return Some(Captured {
                hotkey: Hotkey::single(Key::RAlt),
                sided: None,
            });
        }
        Some(Captured {
            hotkey: Hotkey::single(generic),
            sided: (side != generic).then(|| Hotkey::single(side)),
        })
    }

    fn key(&mut self, vk: u32) -> Option<Captured> {
        self.tap = None;
        let key = key_from_vk(vk)?;
        let altgr = self.altgr_ctrl && self.holds(&[0xA5]);
        Some(Captured {
            hotkey: Hotkey {
                ctrl: self.holds(&[0x11, 0xA2, 0xA3]),
                alt: self.holds(&[0x12, 0xA4]) || (!altgr && self.holds(&[0xA5])),
                shift: self.holds(&[0x10, 0xA0, 0xA1]),
                win: self.holds(&[0x5B, 0x5C]),
                altgr,
                key,
            },
            sided: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(state: &mut CaptureState, vk: u32) -> Option<Captured> {
        assert_eq!(state.feed(vk, 0x1D, true), None);
        state.feed(vk, 0x1D, false)
    }

    fn press(mods: &[u32], vk: u32) -> String {
        let mut s = CaptureState::default();
        for &m in mods {
            s.feed(m, 0x1D, true);
        }
        s.feed(vk, 0, true).unwrap().hotkey.to_string()
    }

    #[test]
    fn a_lone_modifier_is_captured_on_release_with_its_side() {
        for (vk, generic, side) in [
            (0xA0, "Shift", "LShift"),
            (0xA1, "Shift", "RShift"),
            (0xA2, "Ctrl", "LCtrl"),
            (0xA3, "Ctrl", "RCtrl"),
            (0xA4, "Alt", "LAlt"),
            (0xA5, "Alt", "RAlt"),
        ] {
            let got = tap(&mut CaptureState::default(), vk).unwrap();
            assert_eq!(got.hotkey.to_string(), generic);
            assert_eq!(got.sided.unwrap().to_string(), side);
        }
    }

    #[test]
    fn auto_repeat_of_a_modifier_does_not_spoil_it() {
        let mut s = CaptureState::default();
        s.feed(0xA2, 0x1D, true);
        s.feed(0xA2, 0x1D, true);
        assert!(s.feed(0xA2, 0x1D, false).is_some());
    }

    #[test]
    fn two_modifiers_or_a_spoiled_one_capture_nothing() {
        let mut s = CaptureState::default();
        s.feed(0xA2, 0x1D, true);
        s.feed(0xA0, 0x2A, true);
        assert_eq!(s.feed(0xA0, 0x2A, false), None);
        assert_eq!(s.feed(0xA2, 0x1D, false), None);
        s.feed(0xA2, 0x1D, true);
        s.spoil();
        assert_eq!(s.feed(0xA2, 0x1D, false), None);
    }

    #[test]
    fn every_bindable_key_is_captured_including_the_editing_ones() {
        for (vk, name) in [
            (0x1B, "Esc"),
            (0x2E, "Delete"),
            (0x08, "Backspace"),
            (0x09, "Tab"),
            (0x0D, "Enter"),
            (0x0E, "NumEnter"),
            (0x14, "CapsLock"),
            (0x90, "NumLock"),
            (0x91, "ScrollLock"),
            (0x13, "Pause"),
            (0x24, "Home"),
            (0x23, "End"),
            (0x21, "PageUp"),
            (0x22, "PageDown"),
            (0x2D, "Insert"),
            (0x25, "Left"),
            (0x30, "0"),
            (0x60, "Num0"),
            (0x69, "Num9"),
            (0x6A, "NumMultiply"),
            (0x6B, "NumAdd"),
            (0x6D, "NumSubtract"),
            (0x6E, "NumDecimal"),
            (0x6F, "NumDivide"),
            (0xBA, "Oem1"),
            (0xC1, "AbntC1"),
            (0xE2, "Oem102"),
        ] {
            assert_eq!(press(&[], vk), name);
        }
        for c in 'A'..='Z' {
            assert_eq!(press(&[], c as u32), c.to_string());
        }
    }

    #[test]
    fn combinations_shift_symbols_and_altgr_are_told_apart() {
        assert_eq!(press(&[0xA2], 0x43), "Ctrl+C");
        assert_eq!(press(&[0xA2, 0xA4], 0x46), "Ctrl+Alt+F");
        assert_eq!(press(&[0xA0], 0x31), "Shift+1");
        assert_eq!(press(&[0x5B], 0x46), "Win+F");
        let mut s = CaptureState::default();
        s.feed(0xA2, 0x21D, true);
        s.feed(0xA5, 0x38, true);
        let got = s.feed(0x51, 0x10, true).unwrap();
        assert_eq!(got.hotkey.to_string(), "AltGr+Q");
    }

    #[test]
    fn an_altgr_tap_is_the_right_alt_only() {
        let mut s = CaptureState::default();
        s.feed(0xA2, 0x21D, true);
        s.feed(0xA5, 0x38, true);
        s.feed(0xA2, 0x21D, true); // auto-repeat
        assert_eq!(
            s.feed(0xA5, 0x38, false).unwrap().hotkey.to_string(),
            "RAlt"
        );
    }

    #[test]
    fn a_release_without_its_press_captures_nothing() {
        assert_eq!(CaptureState::default().feed(0xA2, 0x1D, false), None);
    }
}
