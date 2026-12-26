//! Watches for single-key shortcuts (see `caxi_core::single` for the rules).
//!
//! `RegisterHotKey` would take a letter away from every program, so single
//! keys use low-level keyboard and mouse hooks instead. The monitor only
//! exists while a single-key shortcut is configured (or, without bindings,
//! while scroll mode wants to hear about focus changes).
//!
//! It has its own thread, so a busy engine never delays the keyboard, and asks
//! UI Automation on another one, so a hung application never blocks a hook.
//! The hook callbacks do no UI Automation, write no log and keep no history:
//! only which keys are down right now. Mouse events are used as "a button or
//! the wheel moved"; the pointer position is not read.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use caxi_core::single::{Moment, Physical, SingleKeys, Trigger, Windows};
use caxi_core::{always_typing, secure_context, watchdog_expired, FocusKind};
use windows::core::{Error, Result};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::keymap::{normalized_vk, physical_key};
use crate::layout;
use crate::{keyhook, process, uia};

/// To the engine: `wParam` = shortcut slot, `lParam` = 1 for a modifier tap.
pub const WM_APP_SINGLE: u32 = WM_APP + 30;
/// To the engine: the focus may have moved (only while observing).
pub const WM_APP_FOCUS_MOVED: u32 = WM_APP + 31;

// To the monitor thread.
const WM_REFOCUS: u32 = WM_APP + 1;
const WM_ANSWER: u32 = WM_APP + 2;
const WM_MASK_MENU: u32 = WM_APP + 3;

/// How often a "not a text field" answer is refreshed.
const REFRESH_MS: u32 = 500;
/// A question unanswered for this long is abandoned with its worker thread.
const WORKER_HUNG_MS: u64 = 5_000;
/// Unassigned virtual key: pressing it while Alt is down keeps the release of
/// Alt from opening the menu bar, and does nothing else.
const VK_MENU_MASK: u16 = 0xE8;
/// Marks our own mask key, so the hook ignores it.
const MASK_MARK: usize = 0x4341_5849; // "CAXI"

static STATE: Mutex<Option<SingleKeys>> = Mutex::new(None);
static ENGINE: AtomicU32 = AtomicU32::new(0);
static MONITOR: AtomicU32 = AtomicU32::new(0);
static OBSERVE: AtomicBool = AtomicBool::new(false);
/// When the oldest activation the engine has not handled yet was sent; 0 = none.
static PENDING_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// Never held across a call into Windows: hooks of other threads lock it too.
fn state() -> MutexGuard<'static, Option<SingleKeys>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The engine handled an activation.
pub fn ack() {
    PENDING_MS.store(0, Ordering::SeqCst);
}

/// Whether `vk` with the modifiers held right now is a shortcut.
pub fn is_bound(vk: u32) -> bool {
    let (shift, altgr) = (down_now(0x10), altgr_now());
    state()
        .as_ref()
        .is_some_and(|s| s.is_bound_chord(vk as usize, shift, altgr))
}

fn down_now(vk: i32) -> bool {
    unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

/// AltGr is the right Alt together with the Ctrl that Windows invented for it.
fn altgr_now() -> bool {
    down_now(0xA5) && state().as_ref().is_some_and(SingleKeys::altgr_ctrl_down)
}

pub fn is_held(vk: u32) -> bool {
    state()
        .as_ref()
        .is_some_and(|s| s.is_held_consumed(vk as usize))
}

pub fn released(vk: u32) {
    if let Some(s) = state().as_mut() {
        s.released_elsewhere(vk as usize);
    }
}

pub struct Monitor {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl Monitor {
    /// Starts the monitor, reporting to the calling thread.
    pub fn start() -> Result<Self> {
        ENGINE.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
        PENDING_MS.store(0, Ordering::SeqCst);
        *state() = Some(SingleKeys::default());
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = thread::Builder::new()
            .name("caxi-single-keys".into())
            .spawn(move || run(ready_tx))
            .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                join: Some(join),
            }),
            other => {
                let _ = join.join();
                *state() = None;
                Err(match other {
                    Ok(Err(e)) => e,
                    _ => Error::from(E_FAIL),
                })
            }
        }
    }

    pub fn bind(&self, bindings: &[(Trigger, usize)], act_in_text: bool) {
        if let Some(s) = state().as_mut() {
            s.bind(bindings);
            s.gate.set_act_in_text(act_in_text);
        }
        post(self.thread_id, WM_REFOCUS, 0, 0);
    }

    /// Whether the engine wants [`WM_APP_FOCUS_MOVED`].
    pub fn observe(&self, on: bool) {
        OBSERVE.store(on, Ordering::SeqCst);
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        post(self.thread_id, WM_QUIT, 0, 0);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        OBSERVE.store(false, Ordering::SeqCst);
        *state() = None;
    }
}

fn post(thread: u32, message: u32, wparam: usize, lparam: isize) -> bool {
    unsafe { PostThreadMessageW(thread, message, WPARAM(wparam), LPARAM(lparam)).is_ok() }
}

/// The foreground window, its focused child, and whether it shows a caret.
fn windows_now() -> (Windows, bool) {
    unsafe {
        let fg = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(fg, None);
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let ok = !fg.is_invalid() && GetGUIThreadInfo(thread, &mut info).is_ok();
        let windows = Windows {
            foreground: fg.0 as isize,
            focus: if ok { info.hwndFocus.0 as isize } else { 0 },
        };
        (windows, ok && !info.hwndCaret.is_invalid())
    }
}

/// Whether any key or mouse button other than `vk` (and those in `ignore`)
/// is physically down.
fn others_down(vk: u32, ignore: &[u32]) -> bool {
    // 0x10..=0x12 repeat what the left/right codes already say.
    (1..=254u32)
        .filter(|&k| k != vk && !(0x10..=0x12).contains(&k) && !ignore.contains(&k))
        .any(|k| down_now(k as i32))
}

// ───────── monitor thread ─────────

struct Probe {
    tx: Sender<(u64, Windows)>,
    rx: Receiver<(u64, Windows, FocusKind, bool)>,
    /// Epoch and start time of the unanswered question.
    inflight: Option<(u64, u64)>,
}

impl Probe {
    fn spawn(monitor: u32) -> Self {
        let (tx, requests) = mpsc::channel::<(u64, Windows)>();
        let (answers, rx) = mpsc::channel();
        thread::spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            let automation = uia::create_automation().ok();
            while let Ok((epoch, windows)) = requests.recv() {
                let (kind, secure) = automation
                    .as_ref()
                    .map_or((FocusKind::Unknown, true), |a| identify(a, windows));
                if answers.send((epoch, windows, kind, secure)).is_err() {
                    break;
                }
                post(monitor, WM_ANSWER, 0, 0);
            }
            drop(automation);
            if com.is_ok() {
                CoUninitialize();
            }
        });
        Self {
            tx,
            rx,
            inflight: None,
        }
    }
}

fn identify(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    windows: Windows,
) -> (FocusKind, bool) {
    let fg = HWND(windows.foreground as *mut _);
    // Caxi's own settings window, whatever the program file is called: its
    // widgets are invisible to UI Automation.
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    if pid == std::process::id() {
        return (FocusKind::Text, true);
    }
    let class = process::class_name(fg);
    let focus_class = process::class_name(HWND(windows.focus as *mut _));
    let exe = process::exe_name(fg);
    let secure = secure_context(&exe, &class) || secure_context("", &focus_class);
    if always_typing(&exe, &class) || always_typing("", &focus_class) {
        // Still ask whether it is a password box: "always active" needs that.
        return (
            FocusKind::Text,
            secure || uia::focus_is_password(automation),
        );
    }
    let shell = matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    );
    let kind = uia::single_key_focus(automation, shell);
    let password = kind == FocusKind::Text && uia::focus_is_password(automation);
    (kind, secure || password)
}

/// Asks about the focus if there is a reason to and it is a good moment.
fn ask(probe: &mut Probe, monitor: u32) {
    let now = now_ms();
    let epoch = match state().as_ref() {
        Some(s) if s.has_bindings() && s.gate.settled(now) => s.gate.epoch(),
        _ => return,
    };
    if let Some((_, since)) = probe.inflight {
        if now.saturating_sub(since) <= WORKER_HUNG_MS {
            return;
        }
        *probe = Probe::spawn(monitor); // the old one ends when it returns
    }
    let (windows, _) = windows_now();
    if probe.tx.send((epoch, windows)).is_ok() {
        probe.inflight = Some((epoch, now));
    }
}

fn run(ready: Sender<Result<u32>>) {
    unsafe {
        let me = GetCurrentThreadId();
        let mut msg = MSG::default();
        // Creates the message queue before anyone posts to it.
        let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
        MONITOR.store(me, Ordering::SeqCst);
        let keyboard = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) {
            Ok(h) => h,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let mouse = match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) {
            Ok(h) => h,
            Err(e) => {
                let _ = UnhookWindowsHookEx(keyboard);
                let _ = ready.send(Err(e));
                return;
            }
        };
        let events = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_FOCUS].map(|event| {
            SetWinEventHook(
                event,
                event,
                None,
                Some(focus_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        });
        let mut probe = Probe::spawn(me);
        let refresh = SetTimer(HWND::default(), 0, REFRESH_MS, None);
        let mut settle = 0usize;
        let _ = ready.send(Ok(me));

        while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
            match msg.message {
                WM_REFOCUS => {
                    // Replaces a pending timer: one question after a burst.
                    settle = SetTimer(
                        HWND::default(),
                        settle,
                        caxi_core::single::SETTLE_MS as u32 + 10,
                        None,
                    );
                }
                WM_TIMER => {
                    if settle != 0 && msg.wParam.0 == settle {
                        let _ = KillTimer(HWND::default(), settle);
                        settle = 0;
                    }
                    ask(&mut probe, me);
                }
                WM_ANSWER => {
                    let mut retry = false;
                    while let Ok((epoch, asked, kind, secure)) = probe.rx.try_recv() {
                        // A classification only: no window title, no text.
                        log::debug!("focus classified: {kind:?}, secure: {secure}");
                        probe.inflight = None;
                        let (current, _) = windows_now();
                        if let Some(s) = state().as_mut() {
                            if current != asked {
                                s.focus_changed(now_ms());
                                retry = true;
                            } else if !s.gate.answer_secure(epoch, kind, secure, current, now_ms())
                            {
                                retry = true;
                            }
                        }
                    }
                    if retry {
                        post(me, WM_REFOCUS, 0, 0);
                    }
                }
                WM_MASK_MENU => mask_menu(),
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }

        let _ = KillTimer(HWND::default(), refresh);
        if settle != 0 {
            let _ = KillTimer(HWND::default(), settle);
        }
        for hook in events {
            if !hook.is_invalid() {
                let _ = UnhookWinEvent(hook);
            }
        }
        let _ = UnhookWindowsHookEx(mouse);
        let _ = UnhookWindowsHookEx(keyboard);
        MONITOR.store(0, Ordering::SeqCst);
    }
}

fn mask_menu() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(VK_MENU_MASK),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MASK_MARK,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// The focus or the foreground window moved.
fn moved() {
    if let Some(s) = state().as_mut() {
        s.focus_changed(now_ms());
    }
    refocus();
}

fn refocus() {
    post(MONITOR.load(Ordering::SeqCst), WM_REFOCUS, 0, 0);
    if OBSERVE.load(Ordering::SeqCst) {
        post(ENGINE.load(Ordering::SeqCst), WM_APP_FOCUS_MOVED, 0, 0);
    }
}

unsafe extern "system" fn focus_proc(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // Focus events of background windows do not matter.
    if event == EVENT_SYSTEM_FOREGROUND || GetAncestor(hwnd, GA_ROOT) == GetForegroundWindow() {
        moved();
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        match wparam.0 as u32 {
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
            | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP => {
                if let Some(s) = state().as_mut() {
                    s.mouse_button(now_ms());
                }
                refocus();
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                if let Some(s) = state().as_mut() {
                    s.wheel();
                }
            }
            _ => {}
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo != MASK_MARK {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            if kb.flags.0 & LLKHF_INJECTED.0 != 0 {
                // Keys made by programs never trigger, but may move the focus.
                if down {
                    moved();
                }
            } else if on_key(
                normalized_vk(kb.vkCode, kb.flags.0 & LLKHF_EXTENDED.0 != 0),
                kb.scanCode,
                down,
            ) {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Returns true when the event must not reach the application.
fn on_key(vk: u32, scan: u32, down: bool) -> bool {
    // A key the active mode uses is its business (and scrolling must not look
    // like a focus change). A press consumed here earlier still ends here.
    if keyhook::mode_reserves(vk) && !is_held(vk) {
        return false;
    }
    let physical = physical_key(vk, scan);
    let now = now_ms();
    let (windows, caret) = windows_now();
    let is_key = physical == Physical::Key;
    let altgr = altgr_now();
    let shift = down_now(0x10);
    let (bound, altgr_ctrl) = state().as_ref().map_or((false, false), |s| {
        (s.is_bound_key(vk as usize), s.altgr_ctrl_down())
    });
    let relevant = !is_key || bound;
    // Shift and AltGr are part of a key's shortcut; the Ctrl of AltGr is part
    // of the right Alt.
    let ignore: &[u32] = match (is_key, altgr) {
        (true, true) => &[0xA0, 0xA1, 0xA2, 0xA5],
        (true, false) => &[0xA0, 0xA1],
        (false, _) if vk == 0xA5 && altgr_ctrl => &[0xA2],
        _ => &[],
    };
    let pending = PENDING_MS.load(Ordering::SeqCst);
    let moment = Moment {
        now,
        windows,
        others_down: relevant && others_down(vk, ignore),
        shift,
        altgr,
        dead_key: is_key && down && layout::is_dead_key(vk),
        caret,
        reserved: pending != 0 && watchdog_expired(now, pending),
    };
    let decision = match state().as_mut() {
        Some(s) if down => s.key_down(vk as usize, physical, moment),
        Some(s) => s.key_up(vk as usize, physical, moment),
        None => return false,
    };
    if let Some(slot) = decision.fire {
        let _ = PENDING_MS.compare_exchange(0, now.max(1), Ordering::SeqCst, Ordering::SeqCst);
        post(
            ENGINE.load(Ordering::SeqCst),
            WM_APP_SINGLE,
            slot,
            isize::from(!is_key),
        );
    }
    if decision.mask_menu {
        post(MONITOR.load(Ordering::SeqCst), WM_MASK_MENU, 0, 0);
    }
    if decision.refocus {
        refocus();
    }
    decision.swallow
}
