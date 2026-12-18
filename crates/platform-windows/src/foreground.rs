//! Notifies the engine thread when the foreground window changes, so the
//! profile (and its shortcuts) can follow the active application without polling.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    PostThreadMessageW, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT, WM_APP,
};

/// Thread message: the foreground window changed. `wParam` = new HWND.
pub const WM_APP_FOREGROUND: u32 = WM_APP + 20;

static OWNER: AtomicU32 = AtomicU32::new(0);

pub struct ForegroundWatcher(HWINEVENTHOOK);

impl ForegroundWatcher {
    /// Must be created on the thread that pumps messages; events arrive as
    /// [`WM_APP_FOREGROUND`] thread messages.
    pub fn new(thread_id: u32) -> Option<Self> {
        OWNER.store(thread_id, Ordering::SeqCst);
        let h = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if h.is_invalid() {
            log::warn!("could not watch foreground changes");
            None
        } else {
            Some(Self(h))
        }
    }
}

impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
        OWNER.store(0, Ordering::SeqCst);
    }
}

unsafe extern "system" fn callback(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let owner = OWNER.load(Ordering::SeqCst);
    if owner != 0 {
        let _ = PostThreadMessageW(owner, WM_APP_FOREGROUND, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}
