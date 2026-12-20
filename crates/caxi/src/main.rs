//! Caxi entry point: single-instance check, logging, config (with migration
//! from Clickless), GUI.

// No console window in release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// The GUI is Windows-only; on other systems only the portable modules are built (for tests).
#![cfg_attr(not(windows), allow(dead_code))]

mod branding;
mod capture;
mod logger;
mod settings;
mod text;
mod validate;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() -> eframe::Result {
    use std::sync::Arc;

    use caxi_windows::{autostart::BACKGROUND_ARG, instance};
    use eframe::egui::{IconData, ViewportBuilder};

    caxi_windows::ensure_dpi_awareness();
    let background = std::env::args().any(|a| a == BACKGROUND_ARG);
    let config_path = settings::default_config_path();
    logger::init(&config_path.with_file_name("caxi.log"));
    // Diagnostic mode (off unless asked for): argument, environment variable or marker file.
    let diag_path = config_path.with_file_name("caxi-diagnostico.log");
    let diag_forced = std::env::args().any(|a| a == "--diagnostico")
        || std::env::var("CAXI_DIAG").is_ok_and(|v| v == "1")
        || config_path.with_file_name("caxi-diagnostico.on").exists();
    caxi_windows::diag::init(&diag_path, diag_forced);
    log::info!(
        "Caxi {} starting (background: {background})",
        env!("CARGO_PKG_VERSION")
    );

    // Two instances would fight over the global hotkeys.
    let Some(_instance_guard) = instance::acquire() else {
        log::info!("another instance is already running");
        if !background {
            instance::show_existing_window(app::WINDOW_TITLE);
        }
        return Ok(());
    };

    let legacy = settings::legacy_config_path();
    let (store, notices) = settings::ConfigStore::load(config_path, Some(&legacy));
    for n in &notices {
        log::warn!("config: {n}");
    }
    let store = Arc::new(store);

    let icon = IconData {
        rgba: branding::icon_rgba(256),
        width: 256,
        height: 256,
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(app::WINDOW_TITLE)
            .with_inner_size([900.0, 660.0])
            .with_min_inner_size([760.0, 520.0])
            .with_icon(icon)
            // Started by Windows at sign-in: stay in the tray, no window.
            .with_visible(!background),
        ..Default::default()
    };

    let result = eframe::run_native(
        "Caxi",
        options,
        Box::new(move |cc| Ok(Box::new(app::CaxiApp::new(cc, store, notices)?))),
    );
    log::info!("Caxi exiting");
    result
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Caxi currently supports Windows only. See README.md for the roadmap.");
    std::process::exit(1);
}
