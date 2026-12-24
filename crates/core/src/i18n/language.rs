//! The supported languages and how locale identifiers map onto them.
//!
//! Adding a language: one catalog in `crates/core/locales/` and one line in
//! [`LANGUAGES`]. Nothing else in the program changes (see
//! `docs/TRANSLATING.md`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(super) struct Info {
    /// Identifier stored in `config.toml`.
    pub tag: &'static str,
    /// Embedded translation catalog.
    pub catalog: &'static str,
}

macro_rules! info {
    ($tag:literal) => {
        Info {
            tag: $tag,
            catalog: include_str!(concat!("../../locales/", $tag, ".toml")),
        }
    };
}

/// Order of the language menu. Each primary subtag (`pt`, `en`, `es`) selects
/// the first entry that has it.
pub(super) static LANGUAGES: &[Info] = &[info!("pt-BR"), info!("en-US"), info!("es")];

/// One supported interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language(pub(super) u8);

impl Language {
    pub const PT_BR: Language = Language(0);
    pub const EN_US: Language = Language(1);
    pub const ES: Language = Language(2);
    /// Used when Windows reports no supported language, and for any
    /// translation that is missing.
    pub const FALLBACK: Language = Language::EN_US;

    pub fn all() -> impl Iterator<Item = Language> {
        (0..LANGUAGES.len()).map(|i| Language(i as u8))
    }

    /// `pt-BR`, `en-US`, `es`.
    pub fn tag(self) -> &'static str {
        LANGUAGES[usize::from(self.0)].tag
    }

    /// The language's name in that language.
    pub fn native_name(self) -> &'static str {
        super::translate(self, "language.native_name")
    }

    /// Maps any locale identifier (`pt-PT`, `es_MX`, `en-GB`, `zh-Hant-TW`,
    /// `es-ES.UTF-8`) by its primary subtag. `None` if it is not supported.
    pub fn from_tag(tag: &str) -> Option<Language> {
        let primary = tag.trim().split(['-', '_', '.', '@']).next()?;
        if primary.is_empty() {
            return None;
        }
        Language::all().find(|l| {
            l.tag()
                .split('-')
                .next()
                .is_some_and(|p| p.eq_ignore_ascii_case(primary))
        })
    }

    /// The first supported language of a preference list, best first.
    pub fn from_preferences<S: AsRef<str>>(tags: &[S]) -> Option<Language> {
        tags.iter().find_map(|t| Language::from_tag(t.as_ref()))
    }
}

/// What the user chose: follow Windows, or one fixed language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LanguagePreference {
    #[default]
    Auto,
    Fixed(Language),
}

impl LanguagePreference {
    pub const AUTO_TAG: &'static str = "auto";

    pub fn as_tag(self) -> &'static str {
        match self {
            LanguagePreference::Auto => Self::AUTO_TAG,
            LanguagePreference::Fixed(l) => l.tag(),
        }
    }

    /// A stored value. Anything unrecognised means "follow Windows".
    pub fn parse(value: &str) -> Self {
        let value = value.trim().replace('_', "-");
        Language::all()
            .find(|l| l.tag().eq_ignore_ascii_case(&value))
            .map_or(LanguagePreference::Auto, LanguagePreference::Fixed)
    }

    /// The language to show. `detected` is what Windows asked for, if anything.
    pub fn resolve(self, detected: Option<Language>) -> Language {
        match self {
            LanguagePreference::Fixed(l) => l,
            LanguagePreference::Auto => detected.unwrap_or(Language::FALLBACK),
        }
    }
}

impl Serialize for LanguagePreference {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_tag())
    }
}

/// Never fails on a bad value (wrong text or wrong type), so a typo in a
/// hand-edited file cannot discard the rest of the configuration.
impl<'de> Deserialize<'de> for LanguagePreference {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = toml::Value::deserialize(d)?;
        Ok(value.as_str().map_or(Self::Auto, Self::parse))
    }
}
