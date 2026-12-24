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

    use caxi_core::{i18n, Language};
    use caxi_windows::{autostart::BACKGROUND_ARG, instance, locale};
    use eframe::egui::{IconData, ViewportBuilder};

    caxi_windows::ensure_dpi_awareness();
    let background = std::env::args().any(|a| a == BACKGROUND_ARG);
    let config_path = settings::default_config_path();
    logger::init(&config_path.with_file_name("caxi.log"));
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
    // Before the engine exists, so the tray is built in the right language.
    // Windows is asked at every start; a manual choice takes priority.
    let detected = locale::detect();
    let language = store.get().language.resolve(detected);
    i18n::set_language(language);
    log::info!(
        "interface language: {} (Windows: {})",
        language.tag(),
        detected.map_or("unsupported or unknown", |l| l.tag())
    );
    // The log is technical and stays in English.
    for n in &notices {
        log::warn!("config: {}", n.render(Language::EN_US));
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
        Box::new(move |cc| Ok(Box::new(app::CaxiApp::new(cc, store, notices, detected)?))),
    );
    log::info!("Caxi exiting");
    result
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Caxi currently supports Windows only. See README.md for the roadmap.");
    std::process::exit(1);
}
