//! Diagnostic mode: an optional, detailed log of how Caxi finds and labels the
//! Start menu and Search (`caxi-diagnostico.log`, next to the configuration).
//!
//! Off by default and switched on at run time, no rebuild needed: the
//! "Registrar diagnóstico" option in Settings, the `--diagnostico` argument,
//! the `CAXI_DIAG=1` environment variable, or an (empty) file called
//! `caxi-diagnostico.on` in the configuration folder.
//!
//! Privacy: nothing the user typed, no search text, no window titles and no
//! element names are ever written. Only process names, window classes,
//! rectangles, counts, timings and error codes.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 2 * 1024 * 1024;

static CONFIG_ON: AtomicBool = AtomicBool::new(false);
static FORCED_ON: AtomicBool = AtomicBool::new(false);
static SINK: OnceLock<Mutex<Option<File>>> = OnceLock::new();
static PATH: OnceLock<PathBuf> = OnceLock::new();

/// True when diagnostics are on (by setting or by one of the switches).
pub fn enabled() -> bool {
    CONFIG_ON.load(Ordering::Relaxed) || FORCED_ON.load(Ordering::Relaxed)
}

/// Remembers where the log goes and whether a switch outside Settings forces it on.
pub fn init(path: &Path, forced: bool) {
    let _ = PATH.set(path.to_path_buf());
    FORCED_ON.store(forced, Ordering::Relaxed);
    if forced {
        open_sink();
        header();
    }
}

/// The "Registrar diagnóstico" setting changed.
pub fn set_from_config(on: bool) {
    let was = enabled();
    CONFIG_ON.store(on, Ordering::Relaxed);
    if !was && enabled() {
        open_sink();
        header();
    }
}

pub fn log_path() -> Option<&'static Path> {
    PATH.get().map(|p| p.as_path())
}

fn open_sink() {
    let Some(path) = PATH.get() else { return };
    let cell = SINK.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = cell.lock() else { return };
    if guard.is_some() {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::metadata(path)
        .map(|m| m.len() > MAX_BYTES)
        .unwrap_or(false)
    {
        let _ = fs::rename(path, path.with_extension("log.old"));
    }
    *guard = OpenOptions::new().create(true).append(true).open(path).ok();
}

fn stamp() -> String {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let s = d.as_secs() % 86_400;
    format!(
        "{:02}:{:02}:{:02}.{:03}Z",
        s / 3600,
        s % 3600 / 60,
        s % 60,
        d.subsec_millis()
    )
}

/// Writes one line. Prefer the [`diag!`] macro, which skips formatting when off.
pub fn write(line: &str) {
    let Some(cell) = SINK.get() else { return };
    if let Ok(mut g) = cell.lock() {
        if let Some(f) = g.as_mut() {
            let _ = writeln!(f, "{} [{:?}] {line}", stamp(), std::thread::current().id());
            let _ = f.flush();
        }
    }
}

#[macro_export]
macro_rules! diag {
    ($($arg:tt)*) => {
        if $crate::diag::enabled() {
            $crate::diag::write(&format!($($arg)*));
        }
    };
}

fn reg_string(key: &winreg::RegKey, name: &str) -> String {
    key.get_value::<String, _>(name).unwrap_or_default()
}

fn header() {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let ver = winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .ok();
    let (product, build, ubr, display) = match &ver {
        Some(k) => (
            reg_string(k, "ProductName"),
            reg_string(k, "CurrentBuild"),
            k.get_value::<u32, _>("UBR").unwrap_or(0),
            reg_string(k, "DisplayVersion"),
        ),
        None => Default::default(),
    };
    write("================ Caxi diagnóstico ================");
    write(&format!(
        "Caxi {} | Windows: {product} {display} build {build}.{ubr}",
        env!("CARGO_PKG_VERSION")
    ));
    write("Sem nomes de elementos, títulos de janela ou texto digitado neste arquivo.");
    write("Janelas do menu Iniciar/Pesquisa: ver linhas 'surface', 'scan', 'label', 'z-order'.");
}

/// Logs the environment of the monitors once per session.
pub fn log_displays() {
    if !enabled() {
        return;
    }
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CMONITORS, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    };
    let (n, w, h) = unsafe {
        (
            GetSystemMetrics(SM_CMONITORS),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    write(&format!("displays: monitors={n} virtual_desktop={w}x{h}"));
}
