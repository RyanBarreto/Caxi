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
//! when no Ctrl/Alt/Win/Shift is held and Caxi is *sure* that no text field
//! has the focus (an unknown answer counts as "a text field might have it");
//! every other key (including Alt+Tab) keeps working normally.
//!
//! Additional safety nets (both modes):
//! * At most one hook exists at a time; a second `install_*` fails instead of
//!   overwriting the shared state of the first.
//! * Nothing is swallowed when no thread would receive the key.
//! * The first key-down of a press decides who owns it; repeats and the
//!   release follow, so no key is left stuck in the application.
//! * A watchdog: if the engine thread stops calling [`heartbeat`] for longer
//!   than `caxi_core::typing::WATCHDOG_MS`, every new press passes through.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use caxi_core::{
    should_swallow_scroll_key, watchdog_expired, KeyPress, ScrollAction, ScrollKeyContext,
};
use windows::core::Result;
use windows::Win32::Foundation::{E_FAIL, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::keymap::{hint_char, is_modifier_vk, normalized_vk, VK_BACK, VK_ESCAPE};
use crate::singlekey;

/// Hint mode: a hint character, Backspace or Esc. `wParam` = virtual-key code.
pub const WM_APP_HINT_KEY: u32 = WM_APP + 10;
/// Hint mode: a key that is not part of hint mode was pressed.
pub const WM_APP_HINT_CANCEL: u32 = WM_APP + 11;
/// Scroll mode: `wParam` = action code, `lParam` = 1 (down) or 0 (up).
pub const WM_APP_SCROLL_KEY: u32 = WM_APP + 12;

const MODE_HINT: u8 = 0;
const MODE_SCROLL: u8 = 1;

static OWNER_THREAD: AtomicU32 = AtomicU32::new(0);
/// True while a [`KeyHook`] exists (the hook state below is shared).
static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Milliseconds (see [`now_ms`]) of the engine's last sign of life.
static HEARTBEAT_MS: AtomicU64 = AtomicU64::new(0);
static EPOCH: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Called by the engine thread whenever it is alive and pumping messages.
/// Without it the hook stops swallowing keys (see the module docs).
pub fn heartbeat() {
    HEARTBEAT_MS.store(now_ms(), Ordering::SeqCst);
}
static MODE: AtomicU8 = AtomicU8::new(MODE_HINT);
/// Virtual-key of the hotkey's main key while it is still physically held
/// (its auto-repeat must not be read as hint input). 0 = none.
static HELD_HOTKEY_VK: AtomicU32 = AtomicU32::new(0);

const ACTION_SLOTS: usize = 10;
/// Virtual-key bound to each scroll action code (0 = unbound).
static SCROLL_VK: [AtomicU32; ACTION_SLOTS] = [const { AtomicU32::new(0) }; ACTION_SLOTS];
/// Set by the engine while a text field has the focus.
static SCROLL_PASS: AtomicBool = AtomicBool::new(false);
/// Who owns each key that is currently down (see [`KeyPress`]).
static KEYS: Mutex<[KeyPress; 256]> = Mutex::new([KeyPress::UP; 256]);

fn keys() -> MutexGuard<'static, [KeyPress; 256]> {
    // Only the hook thread uses it; a poisoned table is still valid data.
    KEYS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keys already down when the hook starts belong to the application until they
/// are released. `skip` is the hotkey's main key, which was never delivered.
fn reset_keys(skip: u32) {
    let now = now_ms();
    for (vk, key) in keys().iter_mut().enumerate() {
        let held = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
        *key = if held && vk as u32 != skip {
            KeyPress::held_by_application(now)
        } else {
            KeyPress::UP
        };
    }
}

/// Whether the active mode uses this key, which then has priority over any
/// single-key shortcut.
pub fn mode_reserves(vk: u32) -> bool {
    if !HOOK_ACTIVE.load(Ordering::SeqCst) {
        return false;
    }
    if MODE.load(Ordering::SeqCst) == MODE_SCROLL {
        vk != 0 && SCROLL_VK.iter().any(|s| s.load(Ordering::SeqCst) == vk)
    } else {
        hint_char(vk).is_some() || vk == VK_BACK || vk == VK_ESCAPE
    }
}

pub fn action_code(a: ScrollAction) -> usize {
    a.code()
}

/// Lets the engine pause scroll keys while the user types in a text field.
pub fn set_scroll_passthrough(on: bool) {
    SCROLL_PASS.store(on, Ordering::SeqCst);
}

/// Replaces the keys bound to scroll actions while the hook is running (the
/// configuration or the site profile changed). Keys already swallowed keep
/// their pending release.
pub fn update_scroll_bindings(bindings: &[(u32, ScrollAction)]) {
    for s in &SCROLL_VK {
        s.store(0, Ordering::SeqCst);
    }
    for (vk, a) in bindings {
        SCROLL_VK[action_code(*a)].store(*vk, Ordering::SeqCst);
    }
}

pub struct KeyHook {
    handle: HHOOK,
}

impl KeyHook {
    /// Hint-mode hook, installed on the calling thread (which must pump messages).
    pub fn install_hints(hotkey_vk: u32) -> Result<Self> {
        Self::acquire()?;
        unsafe {
            heartbeat();
            MODE.store(MODE_HINT, Ordering::SeqCst);
            OWNER_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            // A single-key shortcut was consumed by its monitor, so Windows
            // does not report it as held.
            let held = (GetAsyncKeyState(hotkey_vk as i32) as u16 & 0x8000) != 0
                || singlekey::is_held(hotkey_vk);
            HELD_HOTKEY_VK.store(if held { hotkey_vk } else { 0 }, Ordering::SeqCst);
            reset_keys(if held { hotkey_vk } else { 0 });
            Self::hook()
        }
    }

    /// Scroll-mode hook. `bindings` = (virtual-key, action). With
    /// `start_paused` the keys pass through from the first instant, until the
    /// engine decides otherwise with [`set_scroll_passthrough`].
    pub fn install_scroll(bindings: &[(u32, ScrollAction)], start_paused: bool) -> Result<Self> {
        Self::acquire()?;
        unsafe {
            heartbeat();
            for s in &SCROLL_VK {
                s.store(0, Ordering::SeqCst);
            }
            for (vk, a) in bindings {
                SCROLL_VK[action_code(*a)].store(*vk, Ordering::SeqCst);
            }
            reset_keys(0);
            SCROLL_PASS.store(start_paused, Ordering::SeqCst);
            MODE.store(MODE_SCROLL, Ordering::SeqCst);
            OWNER_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            HELD_HOTKEY_VK.store(0, Ordering::SeqCst);
            Self::hook()
        }
    }

    /// Claims the single hook slot.
    fn acquire() -> Result<()> {
        if HOOK_ACTIVE
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(windows::core::Error::new(
                E_FAIL,
                "a keyboard hook is already installed",
            ));
        }
        Ok(())
    }

    /// Installs the hook; the slot must have been claimed with `acquire`.
    unsafe fn hook() -> Result<Self> {
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) {
            Ok(handle) => Ok(Self { handle }),
            Err(e) => {
                OWNER_THREAD.store(0, Ordering::SeqCst);
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                Err(e)
            }
        }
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
        HOOK_ACTIVE.store(false, Ordering::SeqCst);
    }
}

fn pressed(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        let vk = normalized_vk(kb.vkCode, kb.flags.0 & LLKHF_EXTENDED.0 != 0);
        let owner = OWNER_THREAD.load(Ordering::SeqCst);
        // Nothing is swallowed when nobody would receive the key, or when the
        // engine thread stopped answering (it can no longer cancel the mode).
        let stalled = watchdog_expired(now_ms(), HEARTBEAT_MS.load(Ordering::SeqCst));
        if !injected && !is_modifier_vk(vk) && owner != 0 {
            let msg = wparam.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let handled = if MODE.load(Ordering::SeqCst) == MODE_SCROLL {
                scroll_key(vk, down, owner, stalled)
            } else {
                hint_key(vk, down, owner, stalled)
            };
            if handled {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn post(owner: u32, message: u32, wparam: usize, lparam: isize) {
    unsafe {
        let _ = PostThreadMessageW(owner, message, WPARAM(wparam), LPARAM(lparam));
    }
}

/// Returns true when the key must be swallowed.
fn hint_key(vk: u32, down: bool, owner: u32, stalled: bool) -> bool {
    // Release of the key that opened hint mode: swallow, it was never delivered.
    if HELD_HOTKEY_VK.load(Ordering::SeqCst) == vk {
        if !down {
            HELD_HOTKEY_VK.store(0, Ordering::SeqCst);
            singlekey::released(vk);
        }
        return true;
    }
    let is_hint_key = hint_char(vk).is_some() || vk == VK_BACK || vk == VK_ESCAPE;
    let slot = (vk & 0xFF) as usize;
    if !down {
        return keys()[slot].up().is_some();
    }
    // A single-key shortcut that is not a label letter closes hint mode, and
    // is not delivered: the same press must not start it again.
    if !is_hint_key && !stalled && singlekey::is_bound(vk) {
        let consumed = keys()[slot].down(now_ms(), || Some(0)).is_some();
        if consumed {
            post(owner, WM_APP_HINT_CANCEL, 0, 0);
        }
        return consumed;
    }
    let swallow = keys()[slot]
        .down(now_ms(), || (is_hint_key && !stalled).then_some(0))
        .is_some();
    if swallow {
        post(owner, WM_APP_HINT_KEY, vk as usize, 0);
    } else if !is_hint_key {
        post(owner, WM_APP_HINT_CANCEL, 0, 0);
    }
    swallow
}

fn scroll_key(vk: u32, down: bool, owner: u32, stalled: bool) -> bool {
    let slot = (vk & 0xFF) as usize;
    if !down {
        // The action stored at press time: the bindings may have changed since.
        let Some(code) = keys()[slot].up() else {
            return false;
        };
        post(owner, WM_APP_SCROLL_KEY, code as usize, 0);
        return true;
    }
    let decide = || {
        let code = SCROLL_VK
            .iter()
            .position(|s| vk != 0 && s.load(Ordering::SeqCst) == vk)?;
        let modified = pressed(VK_CONTROL)
            || pressed(VK_MENU)
            || pressed(VK_SHIFT)
            || pressed(VK_LWIN)
            || pressed(VK_RWIN);
        should_swallow_scroll_key(ScrollKeyContext {
            modified,
            pass_through: SCROLL_PASS.load(Ordering::SeqCst),
            has_owner: owner != 0,
            stalled,
        })
        .then_some(code as u8)
    };
    let Some(code) = keys()[slot].down(now_ms(), decide) else {
        return false;
    };
    post(owner, WM_APP_SCROLL_KEY, code as usize, 1);
    true
}
