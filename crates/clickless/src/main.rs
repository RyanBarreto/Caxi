//! Clickless entry point.
//!
//! Windows: runs in the background; press Ctrl+Alt+F to show hints over the
//! active window, type a label to activate that element, Esc to cancel.

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use clickless_core::Config;
    use clickless_windows::{pick_hint, Uia};
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    // TODO: load config.toml from %APPDATA%\clickless and parse `hotkey`.
    let config = Config::default();

    unsafe {
        // Without this, coordinates are wrong on scaled (HiDPI) displays.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // 0x46 = 'F'. Hard-coded for the MVP.
        RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x46)?;
    }
    let mut uia = Uia::new()?;
    println!("Clickless running. Press Ctrl+Alt+F to show hints. Ctrl+C here to quit.");

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        if msg.message == WM_HOTKEY {
            let target = unsafe { GetForegroundWindow() };
            match uia.collect(target) {
                Ok(elements) => {
                    // Several UIA nodes can share one rectangle; keep one.
                    let keep = clickless_core::dedupe_by_rect(&elements);
                    let shown: Vec<_> = keep.iter().map(|&i| elements[i].clone()).collect();
                    if let Ok(Some(choice)) = pick_hint(shown, &config.alphabet) {
                        if let Err(e) = uia.activate(keep[choice]) {
                            eprintln!("activation failed: {e}");
                        }
                    }
                }
                Err(e) => eprintln!("could not read window: {e}"),
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "Clickless currently supports Windows only. Linux (X11) is planned; see docs/roadmap in README.md."
    );
    std::process::exit(1);
}
