//! Application identification for profiles: executable, class and title of a window.

use caxi_core::ProcessInfo;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
};

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Full path of the executable of process `pid`, if it can be queried
/// (elevated processes of other users may refuse).
pub fn exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let r =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Executable file name (lower case) of the process owning `hwnd`.
pub fn exe_name(hwnd: HWND) -> String {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    exe_path(pid)
        .map(|p| caxi_core::normalize_exe(&p))
        .unwrap_or_default()
}

pub fn info(hwnd: HWND) -> ProcessInfo {
    if hwnd.is_invalid() {
        return ProcessInfo::default();
    }
    let mut title = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut title) };
    ProcessInfo {
        exe: exe_name(hwnd),
        title: String::from_utf16_lossy(&title[..n.max(0) as usize]),
        class_name: class_name(hwnd),
    }
}
