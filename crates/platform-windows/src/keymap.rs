//! Translation between Caxi key types and Windows virtual-key codes.
//! Pure functions, so they are unit-tested on every platform.

use caxi_core::single::{Physical, Side, Trigger};
use caxi_core::{Hotkey, Key, OEM_KEYS};

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const VK_BACK: u32 = 0x08;
pub const VK_ESCAPE: u32 = 0x1B;
/// Stands for the keypad Enter, which Windows reports as the main Enter with
/// the "extended" flag. 0x0E is not assigned to any key.
pub const VK_NUMPAD_ENTER: u32 = 0x0E;

/// Keys with one virtual-key code each, both ways.
const FIXED: &[(Key, u32)] = &[
    (Key::Backspace, 0x08),
    (Key::Tab, 0x09),
    (Key::Enter, 0x0D),
    (Key::NumEnter, VK_NUMPAD_ENTER),
    (Key::Pause, 0x13),
    (Key::CapsLock, 0x14),
    (Key::Escape, 0x1B),
    (Key::Space, 0x20),
    (Key::PageUp, 0x21),
    (Key::PageDown, 0x22),
    (Key::End, 0x23),
    (Key::Home, 0x24),
    (Key::Left, 0x25),
    (Key::Up, 0x26),
    (Key::Right, 0x27),
    (Key::Down, 0x28),
    (Key::Insert, 0x2D),
    (Key::Delete, 0x2E),
    (Key::NumMultiply, 0x6A),
    (Key::NumAdd, 0x6B),
    (Key::NumSubtract, 0x6D),
    (Key::NumDecimal, 0x6E),
    (Key::NumDivide, 0x6F),
    (Key::NumLock, 0x90),
    (Key::ScrollLock, 0x91),
    // Side-neutral codes; the keyboard hook tells left from right.
    (Key::Shift, 0x10),
    (Key::Ctrl, 0x11),
    (Key::Alt, 0x12),
    (Key::LShift, 0xA0),
    (Key::RShift, 0xA1),
    (Key::LCtrl, 0xA2),
    (Key::RCtrl, 0xA3),
    (Key::LAlt, 0xA4),
    (Key::RAlt, 0xA5),
];

/// The code the rest of Caxi uses for an event.
pub fn normalized_vk(vk: u32, extended: bool) -> u32 {
    if vk == 0x0D && extended {
        VK_NUMPAD_ENTER
    } else {
        vk
    }
}

/// Windows virtual-key code for a hotkey's main key.
pub fn vk_code(key: Key) -> u32 {
    match key {
        // VK codes for '0'-'9' and 'A'-'Z' equal their ASCII values.
        Key::Char(c) => c.to_ascii_uppercase() as u32,
        Key::F(n) => 0x6F + n as u32, // VK_F1 = 0x70
        Key::Num(n) => 0x60 + n as u32,
        Key::Oem(vk) => vk as u32,
        key => FIXED.iter().find(|f| f.0 == key).map_or(0, |f| f.1),
    }
}

/// The key a (normalised) virtual-key code stands for, if it can be bound.
pub fn key_from_vk(vk: u32) -> Option<Key> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => Key::Char(vk as u8 as char),
        0x60..=0x69 => Key::Num((vk - 0x60) as u8),
        0x70..=0x87 => Key::F((vk - 0x6F) as u8),
        _ => match u8::try_from(vk) {
            Ok(oem) if OEM_KEYS.iter().any(|k| k.0 == oem) => Key::Oem(oem),
            _ => FIXED.iter().find(|f| f.1 == vk)?.0,
        },
    })
}

/// `RegisterHotKey` modifier flags (always with `MOD_NOREPEAT`).
pub fn modifier_flags(h: &Hotkey) -> u32 {
    let mut f = MOD_NOREPEAT;
    if h.ctrl {
        f |= MOD_CONTROL;
    }
    if h.alt {
        f |= MOD_ALT;
    }
    if h.shift {
        f |= MOD_SHIFT;
    }
    if h.win {
        f |= MOD_WIN;
    }
    f
}

/// Character typed for a virtual-key code, if it is a letter or digit
/// (always lowercase). Hint labels only use these.
pub fn hint_char(vk: u32) -> Option<char> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_ascii_lowercase()),
        _ => None,
    }
}

/// Modifier keys that must always pass through the keyboard hook untouched,
/// otherwise the target application would think Ctrl/Alt/Shift/Win is stuck.
pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

/// What a key event means for single-key shortcuts.
///
/// AltGr arrives as a left Ctrl with scan code `0x21D` followed by the right
/// Alt. Windows also invents Shift events (scan codes `0x22A`, `0x236`) around
/// numeric-pad keys.
pub fn physical_key(vk: u32, scan: u32) -> Physical {
    match vk {
        0x10 | 0xA0 | 0xA1 if scan == 0x22A || scan == 0x236 => Physical::OtherModifier,
        0x10 | 0xA0 | 0xA1 => Physical::Shift,
        0x11 | 0xA2 if scan == 0x21D => Physical::AltGrCtrl,
        0x11 | 0xA2 | 0xA3 => Physical::Ctrl,
        0x12 | 0xA4 | 0xA5 => Physical::Alt,
        0x5B | 0x5C => Physical::OtherModifier,
        _ => Physical::Key,
    }
}

/// The hook binding for a shortcut that needs typing protection.
pub fn trigger(h: &Hotkey) -> Option<Trigger> {
    if !h.needs_typing_protection() {
        return None;
    }
    Some(match h.key {
        Key::Ctrl => Trigger::Ctrl(Side::Any),
        Key::LCtrl => Trigger::Ctrl(Side::Left),
        Key::RCtrl => Trigger::Ctrl(Side::Right),
        Key::Alt => Trigger::Alt(Side::Any),
        Key::LAlt => Trigger::Alt(Side::Left),
        Key::RAlt => Trigger::Alt(Side::Right),
        Key::Shift => Trigger::Shift(Side::Any),
        Key::LShift => Trigger::Shift(Side::Left),
        Key::RShift => Trigger::Shift(Side::Right),
        key => Trigger::Key {
            vk: u8::try_from(vk_code(key)).ok()?,
            shift: h.shift,
            altgr: h.altgr,
        },
    })
}

/// `wParam` of `WM_MOUSEWHEEL` / `WM_MOUSEHWHEEL`: wheel delta in the high word
/// (signed 16 bit), no key flags.
pub fn wheel_wparam(delta: i32) -> usize {
    ((delta.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16) as usize) << 16
}

/// `lParam` of the wheel messages: screen coordinates, x in the low word.
pub fn point_lparam(x: i32, y: i32) -> isize {
    (((y as i16 as u16 as u32) << 16) | (x as i16 as u16 as u32)) as i32 as isize
}

/// Inverse of [`wheel_wparam`], used by tests and diagnostics.
pub fn wheel_delta_of(wparam: usize) -> i32 {
    ((wparam >> 16) as u16) as i16 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk_codes() {
        assert_eq!(vk_code(Key::Char('F')), 0x46);
        assert_eq!(vk_code(Key::Char('7')), 0x37);
        assert_eq!(vk_code(Key::F(1)), 0x70);
        assert_eq!(vk_code(Key::F(12)), 0x7B);
        assert_eq!(vk_code(Key::F(24)), 0x87);
        assert_eq!(vk_code(Key::Space), 0x20);
    }

    #[test]
    fn every_bindable_code_maps_both_ways() {
        for vk in 1..=254 {
            if let Some(key) = key_from_vk(vk) {
                assert_eq!(vk_code(key), vk, "{key:?}");
            }
        }
        for (key, _) in FIXED {
            assert!(key_from_vk(vk_code(*key)).is_some(), "{key:?}");
        }
        for (vk, _) in OEM_KEYS {
            assert_eq!(key_from_vk(u32::from(*vk)), Some(Key::Oem(*vk)));
        }
        assert_eq!(normalized_vk(0x0D, true), VK_NUMPAD_ENTER);
        assert_eq!(normalized_vk(0x0D, false), 0x0D);
        // With Num Lock off the keypad reports navigation keys.
        assert_eq!(normalized_vk(0x24, false), 0x24);
    }

    #[test]
    fn flags_always_include_norepeat() {
        let f = modifier_flags(&Hotkey::DEFAULT);
        assert_eq!(f, MOD_NOREPEAT | MOD_CONTROL | MOD_ALT);
        let all = modifier_flags(&"Ctrl+Alt+Shift+Win+A".parse().unwrap());
        assert_eq!(
            all,
            MOD_NOREPEAT | MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN
        );
    }

    #[test]
    fn hint_chars() {
        assert_eq!(hint_char(0x41), Some('a'));
        assert_eq!(hint_char(0x5A), Some('z'));
        assert_eq!(hint_char(0x35), Some('5'));
        assert_eq!(hint_char(VK_ESCAPE), None);
        assert_eq!(hint_char(0x20), None);
    }

    #[test]
    fn wheel_packing_handles_signs() {
        assert_eq!(wheel_delta_of(wheel_wparam(120)), 120);
        assert_eq!(wheel_delta_of(wheel_wparam(-120)), -120);
        assert_eq!(wheel_delta_of(wheel_wparam(-7)), -7);
        assert_eq!(
            wheel_delta_of(wheel_wparam(1_000_000)),
            i16::MAX as i32,
            "clamped"
        );
        // x = 100, y = 200 -> 0x00C8_0064
        assert_eq!(point_lparam(100, 200), 0x00C8_0064);
        // Negative coordinates (monitor left of / above the primary one) keep their sign
        // in the 16-bit halves.
        let lp = point_lparam(-5, -2) as u32;
        assert_eq!((lp & 0xFFFF) as u16 as i16, -5);
        assert_eq!((lp >> 16) as u16 as i16, -2);
    }

    #[test]
    fn modifiers_detected() {
        for vk in [0x10, 0x11, 0x12, 0xA0, 0xA5, 0x5B, 0x5C] {
            assert!(is_modifier_vk(vk));
        }
        assert!(!is_modifier_vk(0x41));
    }

    #[test]
    fn alt_gr_and_fake_shift_are_never_shortcut_modifiers() {
        assert_eq!(physical_key(0xA2, 0x21D), Physical::AltGrCtrl);
        // Told apart from AltGr by the state machine, not by the key.
        assert_eq!(physical_key(0xA5, 0x38), Physical::Alt);
        assert_eq!(physical_key(0xA0, 0x22A), Physical::OtherModifier);
        assert_eq!(physical_key(0xA2, 0x1D), Physical::Ctrl);
        assert_eq!(physical_key(0xA3, 0x1D), Physical::Ctrl);
        assert_eq!(physical_key(0xA4, 0x38), Physical::Alt);
        assert_eq!(physical_key(0x5A, 0x2C), Physical::Key);
    }

    #[test]
    fn only_protected_shortcuts_go_to_the_hook() {
        let t = |s: &str| trigger(&s.parse().unwrap());
        assert_eq!(t("Z"), Some(Trigger::key(0x5A)));
        assert_eq!(t("Ctrl"), Some(Trigger::Ctrl(Side::Any)));
        assert_eq!(t("RShift"), Some(Trigger::Shift(Side::Right)));
        assert_eq!(t("F12"), Some(Trigger::key(0x7B)));
        assert_eq!(
            t("AltGr+Q"),
            Some(Trigger::Key {
                vk: 0x51,
                shift: false,
                altgr: true
            })
        );
        assert_eq!(t("F13"), None);
        assert_eq!(t("Ctrl+Z"), None);
    }
}
