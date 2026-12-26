//! Internationalisation: embedded catalogs, lookup with English fallback and
//! named parameters.
//!
//! * [`tr`] / [`tr_args`] translate into the current language, for text that
//!   is built while it is drawn.
//! * [`Message`] is for text that is *kept* (errors, warnings, the last
//!   action): it stores the key and parameters and is rendered when shown, so
//!   it follows a change of language.
//!
//! Catalogs are compiled into the executable and parsed once, on first use.
//! A missing translation falls back to English, then to the key itself; it
//! never panics.

mod language;

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use language::LANGUAGES;
pub use language::{Language, LanguagePreference};

pub type Catalog = HashMap<String, String>;

static CURRENT: AtomicU8 = AtomicU8::new(Language::FALLBACK.0);

/// Sets the language of the whole process (window, tray, indicator).
pub fn set_language(l: Language) {
    CURRENT.store(l.0, Ordering::Relaxed);
}

pub fn language() -> Language {
    Language(CURRENT.load(Ordering::Relaxed))
}

/// The parsed catalog of `l`.
pub fn catalog(l: Language) -> &'static Catalog {
    static CACHE: OnceLock<Vec<Catalog>> = OnceLock::new();
    static EMPTY: OnceLock<Catalog> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            LANGUAGES
                .iter()
                .map(|i| toml::from_str(i.catalog).unwrap_or_default())
                .collect()
        })
        .get(usize::from(l.0))
        .unwrap_or_else(|| EMPTY.get_or_init(Catalog::new))
}

fn lookup(
    primary: &'static Catalog,
    fallback: &'static Catalog,
    key: &'static str,
) -> &'static str {
    primary
        .get(key)
        .filter(|s| !s.is_empty())
        .or_else(|| fallback.get(key))
        .map_or(key, String::as_str)
}

/// The text of `key` in `l`.
pub fn translate(l: Language, key: &'static str) -> &'static str {
    lookup(catalog(l), catalog(Language::FALLBACK), key)
}

/// The text of `key` in the current language. No allocation.
pub fn tr(key: &'static str) -> &'static str {
    translate(language(), key)
}

/// Replaces each `{name}` of `template` in a single pass, so braces inside a
/// parameter (a file name, say) are left alone. Unknown names stay visible.
pub fn fill(template: &str, args: &[(&str, Cow<'_, str>)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let found = after.find('}').and_then(|close| {
            args.iter()
                .find(|(n, _)| *n == &after[..close])
                .map(|(_, v)| (v, close))
        });
        match found {
            Some((value, close)) => {
                out.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// [`tr`] with parameters.
pub fn tr_args(key: &'static str, args: &[(&str, &str)]) -> String {
    let args: Vec<_> = args.iter().map(|(n, v)| (*n, Cow::Borrowed(*v))).collect();
    fill(tr(key), &args)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Arg {
    Text(String),
    Message(Box<Message>),
    List(Vec<Message>),
}

/// A translatable text kept for later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Empty for text that is not translated (an operating-system error).
    key: &'static str,
    args: Vec<(&'static str, Arg)>,
}

impl Message {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            args: Vec::new(),
        }
    }

    /// Text shown as it is, such as an error described by Windows.
    pub fn raw(text: impl Into<String>) -> Self {
        Self {
            key: "",
            args: vec![("", Arg::Text(text.into()))],
        }
    }

    /// A parameter shown as it is (a name, a path, a shortcut).
    pub fn arg(mut self, name: &'static str, value: impl ToString) -> Self {
        self.args.push((name, Arg::Text(value.to_string())));
        self
    }

    /// A parameter that is itself translated.
    pub fn msg(mut self, name: &'static str, value: Message) -> Self {
        self.args.push((name, Arg::Message(Box::new(value))));
        self
    }

    /// A parameter made of several messages, shown separated by `; `.
    pub fn list(mut self, name: &'static str, values: Vec<Message>) -> Self {
        self.args.push((name, Arg::List(values)));
        self
    }

    pub fn key(&self) -> &'static str {
        self.key
    }

    pub fn render(&self, l: Language) -> String {
        let text = |a: &Arg| -> String {
            match a {
                Arg::Text(t) => t.clone(),
                Arg::Message(m) => m.render(l),
                Arg::List(v) => v.iter().map(|m| m.render(l)).collect::<Vec<_>>().join("; "),
            }
        };
        if self.key.is_empty() {
            return self.args.first().map(|(_, a)| text(a)).unwrap_or_default();
        }
        let args: Vec<_> = self
            .args
            .iter()
            .map(|(n, a)| (*n, Cow::Owned(text(a))))
            .collect();
        fill(translate(l, self.key), &args)
    }

    /// Rendered in the current language.
    pub fn text(&self) -> String {
        self.render(language())
    }
}

#[cfg(test)]
mod tests;
