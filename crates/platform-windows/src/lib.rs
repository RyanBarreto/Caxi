//! Windows backend for Caxi.
//!
//! Threading model (see `docs/architecture.md`):
//!
//! * The **engine thread** ([`engine`]) owns everything that needs a Win32
//!   message loop: the global hotkeys, the tray icon, the overlay windows, the
//!   temporary low-level keyboard hooks and the foreground watcher. It never
//!   touches the GUI.
//! * Slow or blocking UI Automation calls (scanning a window, reading a
//!   browser address, invoking a control) run on short-lived **worker threads**.
//! * The GUI talks to the engine only through [`engine::Command`]s and
//!   [`engine::Event`]s.
//!
//! Pure helpers (`keymap`, `autostart::run_command`) compile and are tested on
//! every OS; everything else is Windows-only.

#[cfg(windows)]
pub mod apps;
pub mod autostart;
pub mod capture;
pub mod keymap;
pub mod locale;

#[cfg(windows)]
mod capturehook;
#[cfg(windows)]
pub mod dialogs;
#[cfg(windows)]
pub mod engine;
#[cfg(windows)]
mod foreground;
#[cfg(windows)]
mod gdi;
#[cfg(windows)]
pub mod instance;
#[cfg(windows)]
mod keyhook;
#[cfg(windows)]
pub mod layout;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod process;
#[cfg(windows)]
mod scrollmode;
#[cfg(windows)]
mod singlekey;
#[cfg(windows)]
mod sitewatch;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod uia;

#[cfg(windows)]
pub use engine::{
    spawn, Command, ContextInfo, EngineHandle, Event, HotkeyKind, TrayIconImage, UiBridge,
};
#[cfg(windows)]
pub use uia::ActivationMethod;

/// Makes the process per-monitor DPI aware (v2) before any window exists, so
/// UI Automation rectangles and overlay coordinates are in the same physical
/// pixels on every monitor and scale. winit does this too when the first window
/// is created; doing it first makes it independent of that order. Harmless if
/// already set.
#[cfg(windows)]
pub fn ensure_dpi_awareness() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
