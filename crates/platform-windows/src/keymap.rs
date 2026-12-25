//! Translation between Caxi key types and Windows virtual-key codes.
//! Pure functions, so they are unit-tested on every platform.

use caxi_core::single::{Physical, Trigger};
use caxi_core::{Hotkey, Key};

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const VK_BACK: u32 = 0x08;
pub const VK_ESCAPE: u32 = 0x1B;

/// Windows virtual-key code for a hotkey's main key.
pub fn vk_code(key: Key) -> u32 {
    match key {
        // VK codes for '0'-'9' and 'A'-'Z' equal their ASCII values.
        Key::Char(c) => c.to_ascii_uppercase() as u32,
        Key::F(n) => 0x6F + n as u32, // VK_F1 = 0x70
        Key::Space => 0x20,
        Key::Enter => 0x0D,
        Key::Tab => 0x09,
        Key::Escape => 0x1B,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        // Side-neutral codes; the keyboard hook tells left from right.
        Key::Shift => 0x10,
        Key::Ctrl => 0x11,
        Key::Alt => 0x12,
    }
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
/// Alt, so neither of them may ever count as a shortcut. Windows also invents
/// Shift events (scan codes `0x22A`, `0x236`) around numeric-pad keys.
pub fn physical_key(vk: u32, scan: u32) -> Physical {
    match vk {
        0x10 | 0xA0 | 0xA1 if scan == 0x22A || scan == 0x236 => Physical::OtherModifier,
        0x10 | 0xA0 | 0xA1 => Physical::Shift,
        0x11 | 0xA2 if scan == 0x21D => Physical::OtherModifier,
        0x11 | 0xA2 | 0xA3 => Physical::Ctrl,
        0x12 | 0xA4 => Physical::Alt,
        0xA5 | 0x5B | 0x5C => Physical::OtherModifier,
        _ => Physical::Key,
    }
}

/// The hook binding for a shortcut that needs typing protection.
pub fn trigger(h: &Hotkey) -> Option<Trigger> {
    if !h.needs_typing_protection() {
        return None;
    }
    Some(match h.key {
        Key::Ctrl => Trigger::Ctrl,
        Key::Alt => Trigger::Alt,
        Key::Shift => Trigger::Shift,
        key => Trigger::Key(u8::try_from(vk_code(key)).ok()?),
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
        assert_eq!(physical_key(0xA2, 0x21D), Physical::OtherModifier);
        assert_eq!(physical_key(0xA5, 0x38), Physical::OtherModifier);
        assert_eq!(physical_key(0xA0, 0x22A), Physical::OtherModifier);
        assert_eq!(physical_key(0xA2, 0x1D), Physical::Ctrl);
        assert_eq!(physical_key(0xA3, 0x1D), Physical::Ctrl);
        assert_eq!(physical_key(0xA4, 0x38), Physical::Alt);
        assert_eq!(physical_key(0x5A, 0x2C), Physical::Key);
    }

    #[test]
    fn only_protected_shortcuts_go_to_the_hook() {
        let t = |s: &str| trigger(&s.parse().unwrap());
        assert_eq!(t("Z"), Some(Trigger::Key(0x5A)));
        assert_eq!(t("Ctrl"), Some(Trigger::Ctrl));
        assert_eq!(t("F12"), Some(Trigger::Key(0x7B)));
        assert_eq!(t("F13"), None);
        assert_eq!(t("Ctrl+Z"), None);
    }
}
