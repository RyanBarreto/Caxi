//! What the active keyboard layout prints on each key. Nothing here changes
//! the pending dead-key state: `ToUnicode`, which does, is never called.

use caxi_core::{Hotkey, Key};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MapVirtualKeyExW, VkKeyScanExW, HKL, MAPVK_VK_TO_CHAR,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::keymap::key_from_vk;

/// The layout of the window in front (of this thread if it has none).
fn active() -> HKL {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let layout = GetKeyboardLayout(thread);
        if layout.0.is_null() {
            GetKeyboardLayout(0)
        } else {
            layout
        }
    }
}

fn map(vk: u32) -> u32 {
    unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, active()) }
}

/// The unshifted character of a key, dead or not.
pub fn key_char(vk: u8) -> Option<char> {
    char::from_u32(map(u32::from(vk)) & 0x7FFF_FFFF).filter(|&c| c != '\0')
}

/// Whether the key, unshifted, is a dead key.
pub fn is_dead_key(vk: u32) -> bool {
    map(vk) & 0x8000_0000 != 0
}

/// The key press that types `c` on the active layout, e.g. `!` is Shift+1.
pub fn hotkey_for_char(c: char) -> Option<Hotkey> {
    let mut units = [0u16; 2];
    if c.encode_utf16(&mut units).len() != 1 {
        return None;
    }
    let scan = unsafe { VkKeyScanExW(units[0], active()) };
    if scan == -1 {
        return None;
    }
    let (vk, state) = ((scan & 0xFF) as u32, (scan >> 8) as u8);
    let altgr = state & 0b110 == 0b110;
    let key = key_from_vk(vk)?;
    Some(Hotkey {
        ctrl: !altgr && state & 2 != 0,
        alt: !altgr && state & 4 != 0,
        // A letter typed alone means its key, whatever the case.
        shift: state & 1 != 0 && !matches!(key, Key::Char('A'..='Z')),
        altgr,
        ..Hotkey::single(key)
    })
}
