//! What the application picker shows: programs with a visible window, programs
//! found in the Start menu and in "App Paths", and their icons.
//!
//! Read-only and without elevation: nothing is executed, and nothing is read
//! from other processes beyond the path of their executable. Call from a
//! worker thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use caxi_core::{apps::merge, normalize_exe, AppEntry};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, FILE_FLAGS_AND_ATTRIBUTES,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHGetFileInfoW, ShellLink, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetIconInfo, GetWindowLongW, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, HICON, ICONINFO, WS_EX_TOOLWINDOW,
};

use crate::{process, taskbar};

/// Windows components with windows of their own that are not programs anyone
/// would pick. They can still be chosen with "Procurar…".
const INTERNAL: &[&str] = &[
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "lockapp.exe",
];
const MAX_DEPTH: u32 = 5;
const MAX_SHORTCUTS: usize = 2000;

/// Every program worth offering, one per executable name.
pub fn list() -> Vec<AppEntry> {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut installed = start_menu();
        installed.extend(app_paths());
        let running = running();
        if com.is_ok() {
            CoUninitialize();
        }
        merge(installed, running)
    }
}

/// Name and path of a file chosen by hand. Only its version resource is read.
pub fn describe(path: &Path) -> Option<AppEntry> {
    let is_exe = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe || !path.is_file() {
        return None;
    }
    let full = path.to_string_lossy().into_owned();
    let exe = normalize_exe(&full);
    let name = file_description(&full).unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());
    Some(AppEntry {
        name,
        exe,
        path: full,
        running: false,
        installed: false,
    })
}

unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the Vec passed by `running`, alive for the whole call.
    let list = &mut *(list.0 as *mut Vec<HWND>);
    list.push(hwnd);
    TRUE
}

unsafe fn running() -> Vec<AppEntry> {
    let mut windows: Vec<HWND> = Vec::new();
    let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    let own = std::process::id();
    let mut seen: HashMap<u32, ()> = HashMap::new();
    let mut out = Vec::new();
    for w in windows {
        if !IsWindowVisible(w).as_bool()
            || GetWindowTextLengthW(w) == 0
            || GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
            || taskbar::is_cloaked(w)
        {
            continue;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == 0 || pid == own || seen.insert(pid, ()).is_some() {
            continue;
        }
        let Some(path) = process::exe_path(pid) else {
            continue;
        };
        let exe = normalize_exe(&path);
        if INTERNAL.contains(&exe.as_str()) {
            continue;
        }
        out.push(AppEntry {
            name: file_description(&path).unwrap_or_default(),
            exe,
            path,
            running: true,
            installed: false,
        });
    }
    out
}

fn is_uninstaller(exe: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    exe.starts_with("unins") || name.starts_with("uninstall") || name.starts_with("desinstalar")
}

fn start_menu() -> Vec<AppEntry> {
    let mut links = Vec::new();
    for var in ["APPDATA", "ProgramData"] {
        if let Some(base) = std::env::var_os(var) {
            let dir = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs");
            find_links(&dir, 0, &mut links);
        }
    }
    links.iter().filter_map(|l| shortcut(l)).collect()
}

fn find_links(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if out.len() >= MAX_SHORTCUTS {
            return;
        }
        let path = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() && depth < MAX_DEPTH => find_links(&path, depth + 1, out),
            Ok(t)
                if t.is_file()
                    && path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("lnk")) =>
            {
                out.push(path)
            }
            _ => {}
        }
    }
}

/// Reads the target of a shortcut. The shortcut is loaded, never resolved or run.
fn shortcut(link: &Path) -> Option<AppEntry> {
    let (target, args) = unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        file.Load(&HSTRING::from(link.as_os_str()), STGM_READ)
            .ok()?;
        let mut path = [0u16; 1024];
        shell.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
        let mut args = [0u16; 1024];
        let _ = shell.GetArguments(&mut args);
        (wide(&path), wide(&args))
    };
    let name = link.file_stem()?.to_string_lossy().into_owned();
    let mut target = PathBuf::from(target);
    let mut exe = normalize_exe(&target.to_string_lossy());
    // Squirrel installers (Discord and others) point at their updater and name
    // the real program in the arguments.
    if exe == "update.exe" {
        let real = squirrel_program(&args)?;
        target = newest_app_dir(target.parent()?, &real).unwrap_or_default();
        exe = normalize_exe(&real);
    } else if !target
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
    {
        return None;
    }
    if is_uninstaller(&exe, &name) {
        return None;
    }
    Some(AppEntry {
        name,
        exe,
        path: target.to_string_lossy().into_owned(),
        running: false,
        installed: true,
    })
}

fn squirrel_program(args: &str) -> Option<String> {
    let rest = args.split_once("--processStart")?.1;
    let rest = rest.trim_start_matches(['=', ' ']).trim_start_matches('"');
    let end = rest.to_ascii_lowercase().find(".exe")?;
    Some(rest[..end + 4].to_string())
}

fn newest_app_dir(root: &Path, exe: &str) -> Option<PathBuf> {
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("app-"))
        .map(|e| e.path().join(exe))
        .filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn app_paths() -> Vec<AppEntry> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut out = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(root) = RegKey::predef(hive)
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths")
        else {
            continue;
        };
        for key in root.enum_keys().flatten() {
            let Ok(value) = root
                .open_subkey(&key)
                .and_then(|k| k.get_value::<String, _>(""))
            else {
                continue;
            };
            let path = value.trim().trim_matches('"').to_string();
            let exe = normalize_exe(&path);
            if !path.to_ascii_lowercase().ends_with(".exe") || !Path::new(&path).is_file() {
                continue;
            }
            // Without a version description these are mostly internal helpers.
            let Some(name) = file_description(&path) else {
                continue;
            };
            if is_uninstaller(&exe, &name) {
                continue;
            }
            out.push(AppEntry {
                name,
                exe,
                path,
                running: false,
                installed: true,
            });
        }
    }
    out
}

fn wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// The "FileDescription" of an executable's version resource.
fn file_description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 || size > 1 << 20 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, 0, size, data.as_mut_ptr().cast()).ok()?;
        let query = |key: &str| -> Option<(*const u16, u32)> {
            let key = HSTRING::from(key);
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            let found = VerQueryValueW(
                data.as_ptr().cast(),
                PCWSTR(key.as_ptr()),
                &mut ptr,
                &mut len,
            );
            (found.as_bool() && !ptr.is_null() && len > 0).then_some((ptr as *const u16, len))
        };
        let (translation, bytes) = query(r"\VarFileInfo\Translation")?;
        if bytes < 4 {
            return None;
        }
        let (lang, page) = (*translation, *translation.add(1));
        let (text, chars) = query(&format!(
            r"\StringFileInfo\{lang:04x}{page:04x}\FileDescription"
        ))?;
        let s = wide(std::slice::from_raw_parts(text, chars as usize));
        let s = s.trim();
        (!s.is_empty()).then(|| s.to_string())
    }
}

/// The large icon Explorer shows for the file, as RGBA pixels.
pub fn icon(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    if path.is_empty() || path.starts_with(r"\\") {
        return None; // a network path could block for a long time
    }
    unsafe {
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            &HSTRING::from(path),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let pixels = icon_pixels(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        pixels
    }
}

unsafe fn icon_pixels(icon: HICON) -> Option<(usize, usize, Vec<u8>)> {
    let mut ii = ICONINFO::default();
    GetIconInfo(icon, &mut ii).ok()?;
    let result = (|| {
        let mut bm = BITMAP::default();
        let n = GetObjectW(
            ii.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        );
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if n == 0 || w <= 0 || h <= 0 || w > 256 || h > 256 {
            return None;
        }
        let mut color = bits(ii.hbmColor, w, h)?;
        let opaque_missing = color.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
        // Old icons have no alpha channel: the mask says what is transparent.
        let mask = if opaque_missing {
            bits(ii.hbmMask, w, h)
        } else {
            None
        };
        for (i, p) in color.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p.swap(0, 2); // BGRA -> RGBA
            if opaque_missing {
                let hidden = mask.as_ref().is_some_and(|m| m[i * 4] != 0);
                p[3] = if hidden { 0 } else { 255 };
            }
        }
        Some((w as usize, h as usize, color))
    })();
    let _ = DeleteObject(ii.hbmColor);
    let _ = DeleteObject(ii.hbmMask);
    result
}

/// 32-bit, top-down pixels of a bitmap.
unsafe fn bits(bitmap: HBITMAP, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(HWND::default());
    let lines = GetDIBits(
        dc,
        bitmap,
        0,
        h as u32,
        Some(buf.as_mut_ptr().cast()),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    ReleaseDC(HWND::default(), dc);
    (lines != 0).then_some(buf)
}
