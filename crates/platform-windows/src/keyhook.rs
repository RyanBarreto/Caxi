//! Temporary low-level keyboard hooks used while hints or scroll mode are active.
//!
//! Why a hook instead of giving the overlay keyboard focus: taking focus
//! would close open menus and pop-ups in the target application and change
//! which element "has focus". With the hook the target window stays
//! foreground and simply never sees the keys that Caxi consumes.
//!
//! Safety rules (both modes):
//! * Installed only while the mode is active, removed on `Drop`.
//! * The callback does no work except post a thread message and return, so
//!   it never delays system-wide keyboard input.
//! * Modifier keys always pass through, so Ctrl/Alt/Shift/Win never look
//!   stuck to the target application.
//!
//! Hint mode: hint characters, Esc and Backspace are swallowed; any other key
//! cancels hint mode *and passes through* (Alt+Tab, Enter, arrows keep working).
//!
//! Scroll mode: only the keys bound to scroll actions are swallowed, and only
//! when no Ctrl/Alt/Win/Shift is held and no text field has the focus; every
//! other key (including Alt+Tab) keeps working normally.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

use caxi_core::ScrollAction;
use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::keymap::{hint_char, is_modifier_vk, VK_BACK, VK_ESCAPE};

/// Hint mode: a hint character, Backspace or Esc. `wParam` = virtual-key code.
pub const WM_APP_HINT_KEY: u32 = WM_APP + 10;
/// Hint mode: a key that is not part of hint mode was pressed.
pub const WM_APP_HINT_CANCEL: u32 = WM_APP + 11;
/// Scroll mode: `wParam` = action code, `lParam` = 1 (down) or 0 (up).
pub const WM_APP_SCROLL_KEY: u32 = WM_APP + 12;

const MODE_HINT: u8 = 0;
const MODE_SCROLL: u8 = 1;

static OWNER_THREAD: AtomicU32 = AtomicU32::new(0);
static MODE: AtomicU8 = AtomicU8::new(MODE_HINT);
/// Virtual-key of the hotkey's main key while it is still physically held
/// (its auto-repeat must not be read as hint input). 0 = none.
static HELD_HOTKEY_VK: AtomicU32 = AtomicU32::new(0);

const ACTION_SLOTS: usize = 10;
/// Virtual-key bound to each scroll action code (0 = unbound).
static SCROLL_VK: [AtomicU32; ACTION_SLOTS] = [const { AtomicU32::new(0) }; ACTION_SLOTS];
/// Set by the engine while a text field has the focus.
static SCROLL_PASS: AtomicBool = AtomicBool::new(false);
/// Keys whose press was swallowed, so their release is swallowed too.
static SWALLOWED: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];

pub fn action_code(a: ScrollAction) -> usize {
    a.code()
}

/// Lets the engine pause scroll keys while the user types in a text field.
pub fn set_scroll_passthrough(on: bool) {
    SCROLL_PASS.store(on, Ordering::SeqCst);
}

pub struct KeyHook {
    handle: HHOOK,
}

impl KeyHook {
    /// Hint-mode hook, installed on the calling thread (which must pump messages).
    pub fn install_hints(hotkey_vk: u32) -> Result<Self> {
        unsafe {
            MODE.store(MODE_HINT, Ordering::SeqCst);
            OWNER_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            let held = (GetAsyncKeyState(hotkey_vk as i32) as u16 & 0x8000) != 0;
            HELD_HOTKEY_VK.store(if held { hotkey_vk } else { 0 }, Ordering::SeqCst);
            Self::hook()
        }
    }

    /// Scroll-mode hook. `bindings` = (virtual-key, action).
    pub fn install_scroll(bindings: &[(u32, ScrollAction)]) -> Result<Self> {
        unsafe {
            for s in &SCROLL_VK {
                s.store(0, Ordering::SeqCst);
            }
            for (vk, a) in bindings {
                SCROLL_VK[action_code(*a)].store(*vk, Ordering::SeqCst);
            }
            for s in &SWALLOWED {
                s.store(false, Ordering::SeqCst);
            }
            SCROLL_PASS.store(false, Ordering::SeqCst);
            MODE.store(MODE_SCROLL, Ordering::SeqCst);
            OWNER_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            HELD_HOTKEY_VK.store(0, Ordering::SeqCst);
            Self::hook()
        }
    }

    unsafe fn hook() -> Result<Self> {
        let handle = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0)?;
        Ok(Self { handle })
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.handle);
        }
        OWNER_THREAD.store(0, Ordering::SeqCst);
        SCROLL_PASS.store(false, Ordering::SeqCst);
        for s in &SCROLL_VK {
            s.store(0, Ordering::SeqCst);
        }
    }
}

fn pressed(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        let vk = kb.vkCode;
        if !injected && !is_modifier_vk(vk) {
            let msg = wparam.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let owner = OWNER_THREAD.load(Ordering::SeqCst);
            let handled = if MODE.load(Ordering::SeqCst) == MODE_SCROLL {
                scroll_key(vk, down, owner)
            } else {
                hint_key(vk, down, owner)
            };
            if handled {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Returns true when the key must be swallowed.
fn hint_key(vk: u32, down: bool, owner: u32) -> bool {
    // Release of the key that opened hint mode: swallow, it was never delivered.
    if HELD_HOTKEY_VK.load(Ordering::SeqCst) == vk {
        if !down {
            HELD_HOTKEY_VK.store(0, Ordering::SeqCst);
        }
        return true;
    }
    let is_hint_key = hint_char(vk).is_some() || vk == VK_BACK || vk == VK_ESCAPE;
    if is_hint_key {
        if down && owner != 0 {
            unsafe {
                let _ = PostThreadMessageW(owner, WM_APP_HINT_KEY, WPARAM(vk as usize), LPARAM(0));
            }
        }
        return true; // swallow down and up
    }
    if down && owner != 0 {
        unsafe {
            let _ = PostThreadMessageW(owner, WM_APP_HINT_CANCEL, WPARAM(0), LPARAM(0));
        }
    }
    false
}

fn scroll_key(vk: u32, down: bool, owner: u32) -> bool {
    let slot = (vk & 0xFF) as usize;
    let find = || {
        SCROLL_VK
            .iter()
            .position(|s| s.load(Ordering::SeqCst) == vk && vk != 0)
    };
    if !down {
        if SWALLOWED[slot].swap(false, Ordering::SeqCst) {
            if let Some(code) = find() {
                if owner != 0 {
                    unsafe {
                        let _ =
                            PostThreadMessageW(owner, WM_APP_SCROLL_KEY, WPARAM(code), LPARAM(0));
                    }
                }
            }
            return true;
        }
        return false;
    }
    let Some(code) = find() else { return false };
    let modified = pressed(VK_CONTROL)
        || pressed(VK_MENU)
        || pressed(VK_SHIFT)
        || pressed(VK_LWIN)
        || pressed(VK_RWIN);
    if modified || SCROLL_PASS.load(Ordering::SeqCst) {
        return false; // typing or a shortcut of another application
    }
    SWALLOWED[slot].store(true, Ordering::SeqCst);
    if owner != 0 {
        unsafe {
            let _ = PostThreadMessageW(owner, WM_APP_SCROLL_KEY, WPARAM(code), LPARAM(1));
        }
    }
    true
}
