//! The keyboard hook that feeds [`CaptureState`] while the settings window is
//! waiting for a shortcut.
//!
//! It exists only during a capture and only acts while one of Caxi's own
//! windows is in front. Modifiers, the Windows key, Alt+Tab and Alt+F4 pass
//! through; other keys are consumed so that Tab, Esc or Caps Lock can be
//! chosen without also doing what they usually do. Nothing is stored beyond
//! the one shortcut being formed.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::capture::{CaptureState, Captured};
use crate::keymap::{is_modifier_vk, normalized_vk};

/// To the engine: a shortcut is ready to be collected with [`take`].
pub const WM_APP_CAPTURED: u32 = WM_APP + 32;

struct Shared {
    state: CaptureState,
    result: Option<Captured>,
    /// Keys whose press was consumed, so the release is too.
    swallowed: [bool; 256],
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static OWNER: AtomicU32 = AtomicU32::new(0);

pub struct CaptureHook {
    handle: HHOOK,
}

impl CaptureHook {
    /// Installs on the calling thread, which must pump messages.
    pub fn install() -> Result<Self> {
        *SHARED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Shared {
            state: CaptureState::default(),
            result: None,
            swallowed: [false; 256],
        });
        unsafe {
            OWNER.store(GetCurrentThreadId(), Ordering::SeqCst);
            let handle = SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc), None, 0)?;
            Ok(Self { handle })
        }
    }
}

impl Drop for CaptureHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.handle);
        }
        *SHARED.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// The shortcut announced by [`WM_APP_CAPTURED`].
pub fn take() -> Option<Captured> {
    SHARED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .and_then(|s| s.result.take())
}

fn caxi_in_front() -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

/// Returns true when the event must not be delivered.
fn on_key(kb: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    let in_front = caxi_in_front();
    let vk = normalized_vk(kb.vkCode, kb.flags.0 & LLKHF_EXTENDED.0 != 0);
    let alt_down = kb.flags.0 & LLKHF_ALTDOWN.0 != 0;
    let mut guard = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(shared) = guard.as_mut() else {
        return false;
    };
    let slot = (vk & 0xFF) as usize;
    if !down && shared.swallowed[slot] {
        shared.swallowed[slot] = false;
        return true;
    }
    if !in_front {
        shared.state.spoil();
        return false;
    }
    // Leaving the window must always work.
    if alt_down && matches!(vk, 0x09 | 0x73) {
        shared.state.spoil();
        return false;
    }
    if let Some(captured) = shared.state.feed(vk, kb.scanCode, down) {
        shared.result = Some(captured);
        unsafe {
            let _ = PostThreadMessageW(
                OWNER.load(Ordering::SeqCst),
                WM_APP_CAPTURED,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
    let swallow = down && !is_modifier_vk(vk);
    if swallow {
        shared.swallowed[slot] = true;
    }
    swallow
}

unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.flags.0 & LLKHF_INJECTED.0 == 0 {
            let message = wparam.0 as u32;
            if on_key(kb, message == WM_KEYDOWN || message == WM_SYSKEYDOWN) {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
