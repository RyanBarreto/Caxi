//! Locating the Windows taskbar(s) and the shell flyouts attached to them.
//!
//! No fixed coordinates anywhere: windows are found by class name and their
//! rectangles come from the system, so multiple monitors, DPI scales, docked
//! edges and both Windows 10 and 11 work the same way.

use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
    SetForegroundWindow,
};

use crate::process::{class_name, exe_name};

/// Primary taskbar and the taskbars of other monitors.
pub const TASKBAR_CLASSES: &[&str] = &["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
/// Flyouts that belong to the taskbar (hidden-icons overflow on Windows 10 / 11).
pub const FLYOUT_CLASSES: &[&str] = &[
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];
/// Shell hosts whose windows (Start, Search, quick settings, calendar,
/// notification centre, task view) are labelled like the taskbar.
pub const SHELL_EXES: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "lockapp.exe",
];

pub fn is_taskbar_class(c: &str) -> bool {
    TASKBAR_CLASSES.contains(&c)
}

/// True when the window is "cloaked" by the shell. Start, Search and other
/// XAML shell hosts are never destroyed: when closed they stay *visible* to
/// `IsWindowVisible` but cloaked, so visibility alone cannot tell an open menu
/// from a closed one.
pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    ok.is_ok() && cloaked != 0
}

/// Is `hwnd` currently on screen (visible, not cloaked, not minimised, non-empty)?
pub fn is_on_screen(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_invalid() || !IsWindowVisible(hwnd).as_bool() || is_cloaked(hwnd) {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).is_ok() && r.right > r.left && r.bottom > r.top
    }
}

/// Every window of the Start menu / Search host processes that is on screen
/// right now: the main surface (`Windows.UI.Core.CoreWindow` on Windows 10, the
/// XAML host on 11) plus the pop-ups it opens (power menu, context menus,
/// flyouts), which are separate top-level windows of the same process.
/// Empty when the menu is closed.
pub fn start_surfaces() -> Vec<HWND> {
    struct Ctx {
        out: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        // Cheap checks first: `exe_name` opens the process.
        if is_on_screen(hwnd) && caxi_core::shell::is_start_host_exe(&exe_name(hwnd)) {
            ctx.out.push(hwnd);
        }
        TRUE
    }
    let mut ctx = Ctx { out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// True if `hwnd` belongs to the Start menu / Search host process.
pub fn is_start_surface(hwnd: HWND) -> bool {
    !hwnd.is_invalid() && caxi_core::shell::is_start_host_exe(&exe_name(hwnd))
}

fn visible_windows_with_class(classes: &[&str]) -> Vec<HWND> {
    struct Ctx<'a> {
        classes: &'a [&'a str],
        out: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if IsWindowVisible(hwnd).as_bool() {
            let c = class_name(hwnd);
            if ctx.classes.contains(&c.as_str()) {
                ctx.out.push(hwnd);
            }
        }
        TRUE
    }
    let mut ctx = Ctx {
        classes,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// All visible taskbar windows (one per monitor when the taskbar is shown on all).
pub fn taskbars() -> Vec<HWND> {
    visible_windows_with_class(TASKBAR_CLASSES)
}

/// Visible taskbar flyouts (hidden-icon overflow).
pub fn flyouts() -> Vec<HWND> {
    visible_windows_with_class(FLYOUT_CLASSES)
}

/// True for windows that belong to the shell (taskbar, its flyouts, Start…).
pub fn is_shell_window(hwnd: HWND) -> bool {
    let c = class_name(hwnd);
    is_taskbar_class(&c) || FLYOUT_CLASSES.contains(&c.as_str()) || {
        let exe = exe_name(hwnd);
        SHELL_EXES.contains(&exe.as_str())
    }
}

pub fn autohide_enabled() -> bool {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        (SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32) & ABS_AUTOHIDE != 0
    }
}

/// Fraction (0..=1) of the taskbar that lies on its monitor.
fn visible_fraction(hwnd: HWND) -> f32 {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return 1.0;
        }
        let mon = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
            ..Default::default()
        };
        if !windows::Win32::Graphics::Gdi::GetMonitorInfoW(mon, &mut mi).as_bool() {
            return 1.0;
        }
        let m = mi.rcMonitor;
        let w = (r.right.min(m.right) - r.left.max(m.left)).max(0) as f32;
        let h = (r.bottom.min(m.bottom) - r.top.max(m.top)).max(0) as f32;
        let total = ((r.right - r.left).max(1) * (r.bottom - r.top).max(1)) as f32;
        (w * h) / total
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn modifiers_down() -> bool {
    unsafe {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|k| GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0)
    }
}

/// If the taskbar is set to auto-hide and currently hidden, reveals it with
/// the system's own `Win+T` shortcut. Returns the window that had the focus
/// before, so the caller can give it back. Blocks up to ~1 s: call from a worker.
pub fn reveal_if_hidden(taskbar: HWND) -> Option<HWND> {
    if !autohide_enabled() || visible_fraction(taskbar) > 0.5 {
        return None;
    }
    let previous = unsafe { GetForegroundWindow() };
    // The user is still holding the modifiers of the shortcut that got us here.
    let deadline = Instant::now() + Duration::from_millis(600);
    while modifiers_down() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    let seq = [
        key(VK_LWIN, false),
        key(VIRTUAL_KEY(0x54), false), // T
        key(VIRTUAL_KEY(0x54), true),
        key(VK_LWIN, true),
    ];
    unsafe {
        SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
    let deadline = Instant::now() + Duration::from_millis(600);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(30));
        if visible_fraction(taskbar) > 0.5 {
            std::thread::sleep(Duration::from_millis(120)); // let the slide-in animation finish
            return Some(previous);
        }
    }
    Some(previous)
}

pub fn restore_foreground(hwnd: HWND) {
    if !hwnd.is_invalid() {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Helper kept for completeness: finds a child window by class (used by tests on Windows).
#[allow(dead_code)]
pub fn find_child(parent: HWND, class: &str) -> Option<HWND> {
    let wide: Vec<u16> = class.encode_utf16().chain(Some(0)).collect();
    unsafe { FindWindowExW(parent, None, PCWSTR(wide.as_ptr()), PCWSTR::null()).ok() }
}
