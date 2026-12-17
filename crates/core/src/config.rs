use serde::{Deserialize, Serialize};

/// User configuration, loaded from `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Characters used to build hint labels (home row first is a good idea).
    pub alphabet: String,
    /// Global hotkey that starts hint mode, e.g. "ctrl+alt+f".
    /// NOTE: the Windows MVP still uses a built-in default; parsing this
    /// value is on the roadmap.
    pub hotkey: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            alphabet: "asdfghjkl".into(),
            hotkey: "ctrl+alt+f".into(),
        }
    }
}

impl Config {
    pub fn from_toml_str(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_toml_str("").unwrap(), Config::default());
    }

    #[test]
    fn partial_override() {
        let c = Config::from_toml_str("alphabet = \"jkl\"").unwrap();
        assert_eq!(c.alphabet, "jkl");
        assert_eq!(c.hotkey, Config::default().hotkey);
    }
}
