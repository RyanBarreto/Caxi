//! Shared, persisted configuration.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use caxi_core::{Config, Message};

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// `%APPDATA%\Caxi\config.toml` (falls back to the temp dir if APPDATA is unset).
pub fn default_config_path() -> PathBuf {
    appdata().join("Caxi").join("config.toml")
}

/// Where the previous name of the app (Clickless) kept its settings; read once
/// for the migration and never modified.
pub fn legacy_config_path() -> PathBuf {
    appdata().join("Clickless").join("config.toml")
}

/// Thread-safe holder: the GUI and the engine's callbacks both save through it,
/// so every change reaches the file and nothing overwrites a newer value.
pub struct ConfigStore {
    path: PathBuf,
    config: Mutex<Config>,
}

impl ConfigStore {
    /// Loads (or creates) the config. Returns the store and notes about repairs.
    pub fn load(path: PathBuf, legacy: Option<&Path>) -> (Self, Vec<Message>) {
        let loaded = Config::load_with_migration(&path, legacy);
        (
            Self {
                path,
                config: Mutex::new(loaded.config),
            },
            loaded.warnings,
        )
    }

    pub fn get(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Applies `change` and writes the file. The in-memory value is updated
    /// even if writing fails, and the error is returned for display.
    pub fn update(&self, change: impl FnOnce(&mut Config)) -> io::Result<()> {
        let mut guard = self.config.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut guard);
        guard.save(&self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_persisted_and_survive_reload() {
        let dir = std::env::temp_dir().join(format!("caxi-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");

        let (store, warnings) = ConfigStore::load(path.clone(), None);
        assert!(warnings.is_empty());
        assert!(path.exists());
        store
            .update(|c| c.global.alphabet = "jklfd".into())
            .unwrap();
        store.update(|c| c.enabled = false).unwrap();

        let (again, _) = ConfigStore::load(path, None);
        let c = again.get();
        assert_eq!(c.global.alphabet, "jklfd");
        assert!(!c.enabled);
    }

    #[test]
    fn legacy_clickless_settings_are_imported_on_first_run() {
        let dir = std::env::temp_dir().join(format!("caxi-legacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Clickless")).unwrap();
        let legacy = dir.join("Clickless").join("config.toml");
        std::fs::write(&legacy, "alphabet = \"qwerty\"\nhotkey = \"Ctrl+Alt+G\"\n").unwrap();

        let (store, notes) = ConfigStore::load(dir.join("Caxi").join("config.toml"), Some(&legacy));
        let c = store.get();
        assert_eq!(c.global.alphabet, "qwerty");
        assert_eq!(c.global.hint_hotkey.to_string(), "Ctrl+Alt+G");
        assert!(notes
            .iter()
            .any(|n| n.render(caxi_core::Language::PT_BR).contains("Clickless")));
        assert!(legacy.exists());
    }
}
