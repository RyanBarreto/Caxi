//! "Start with Windows" through the per-user `Run` registry key.
//!
//! Only `HKEY_CURRENT_USER` is touched, so no administrator rights are needed.
//! The registered command passes `--background` so the app starts in the tray
//! instead of opening its window at every sign-in.

use std::path::Path;

/// Name of the value under the `Run` key.
pub const VALUE_NAME: &str = "Caxi";
/// Value written by Clickless, the previous name of this app. It is removed
/// whenever the autostart entry is touched so the program never starts twice.
pub const LEGACY_VALUE_NAME: &str = "Clickless";
/// Argument that starts the app hidden in the tray.
pub const BACKGROUND_ARG: &str = "--background";

/// Builds the command line stored in the registry (path is quoted so paths
/// with spaces work).
pub fn run_command(exe: &Path) -> String {
    format!("\"{}\" {}", exe.display(), BACKGROUND_ARG)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::io;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    /// Adds or removes the autostart entry for the running executable.
    pub fn set_enabled(enabled: bool) -> io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        remove_legacy_entry();
        if enabled {
            let exe = std::env::current_exe()?;
            let (key, _) = hkcu.create_subkey(RUN_KEY)?;
            key.set_value(VALUE_NAME, &run_command(&exe))
        } else {
            let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE) {
                Ok(k) => k,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e),
            };
            match key.delete_value(VALUE_NAME) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
            }
        }
    }

    /// True if the old Clickless entry exists (the user had autostart on).
    pub fn legacy_entry_exists() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_READ)
            .and_then(|k| k.get_value::<String, _>(LEGACY_VALUE_NAME))
            .is_ok()
    }

    /// Deletes the old Clickless entry, if any. Errors are ignored: it is cleanup.
    pub fn remove_legacy_entry() {
        if let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_WRITE)
        {
            let _ = key.delete_value(LEGACY_VALUE_NAME);
        }
    }

    /// True if an autostart entry for Caxi exists (any path).
    pub fn is_enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_READ)
            .and_then(|k| k.get_value::<String, _>(VALUE_NAME))
            .is_ok()
    }

    /// True if the entry exists and points at the running executable.
    pub fn is_enabled_for_current_exe() -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_READ)
            .and_then(|k| k.get_value::<String, _>(VALUE_NAME))
            .map(|v| v.eq_ignore_ascii_case(&run_command(&exe)))
            .unwrap_or(false)
    }
}

#[cfg(windows)]
pub use imp::{
    is_enabled, is_enabled_for_current_exe, legacy_entry_exists, remove_legacy_entry, set_enabled,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_is_quoted_and_backgrounded() {
        let c = run_command(Path::new(r"C:\Program Files\Caxi\caxi.exe"));
        assert_eq!(c, "\"C:\\Program Files\\Caxi\\caxi.exe\" --background");
    }
}
