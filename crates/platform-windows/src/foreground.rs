//! Notifies the engine thread when the foreground window changes, so the
//! profile (and its shortcuts) can follow the active application without polling.

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostThreadMessageW, EVENT_OBJECT_NAMECHANGE,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    WINEVENT_OUTOFCONTEXT, WM_APP,
};

/// Thread message: the foreground window changed. `wParam` = new HWND.
pub const WM_APP_FOREGROUND: u32 = WM_APP + 20;

/// Thread message: the watched window changed its title.
pub const WM_APP_TITLE: u32 = WM_APP + 21;

static OWNER: AtomicU32 = AtomicU32::new(0);
static TITLE_WINDOW: AtomicIsize = AtomicIsize::new(0);

pub struct ForegroundWatcher {
    foreground: HWINEVENTHOOK,
    minimize: HWINEVENTHOOK,
}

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
            let minimize = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_MINIMIZESTART,
                    EVENT_SYSTEM_MINIMIZEEND,
                    None,
                    Some(callback),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            Some(Self {
                foreground: h,
                minimize,
            })
        }
    }
}

impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.foreground);
            if !self.minimize.is_invalid() {
                let _ = UnhookWinEvent(self.minimize);
            }
        }
        OWNER.store(0, Ordering::SeqCst);
    }
}

unsafe extern "system" fn callback(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let owner = OWNER.load(Ordering::SeqCst);
    // After minimising or restoring, what matters is who is in front now.
    let hwnd = if event == EVENT_SYSTEM_FOREGROUND {
        hwnd
    } else {
        GetForegroundWindow()
    };
    if owner != 0 {
        let _ = PostThreadMessageW(owner, WM_APP_FOREGROUND, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

/// Title changes of one browser window (tab switches and navigation). Hooked
/// to that process only, and only while its site matters.
pub struct TitleWatcher(HWINEVENTHOOK);

impl TitleWatcher {
    pub fn new(hwnd: HWND) -> Option<Self> {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 {
            return None;
        }
        TITLE_WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
        let h = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_NAMECHANGE,
                EVENT_OBJECT_NAMECHANGE,
                None,
                Some(title_callback),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        (!h.is_invalid()).then(|| Self(h))
    }
}

impl Drop for TitleWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
    }
}

unsafe extern "system" fn title_callback(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // The window itself (OBJID_WINDOW), not one of the elements inside it.
    let owner = OWNER.load(Ordering::SeqCst);
    if owner != 0
        && id_object == 0
        && id_child == 0
        && hwnd.0 as isize == TITLE_WINDOW.load(Ordering::SeqCst)
    {
        let _ = PostThreadMessageW(owner, WM_APP_TITLE, WPARAM(0), LPARAM(0));
    }
}
