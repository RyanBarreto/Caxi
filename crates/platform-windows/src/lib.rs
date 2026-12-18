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

pub mod autostart;
pub mod keymap;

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
mod overlay;
#[cfg(windows)]
mod process;
#[cfg(windows)]
mod scrollmode;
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
