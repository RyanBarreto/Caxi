//! Platform-independent logic for Caxi.
//!
//! This crate knows nothing about Windows, X11 or Wayland. Platform crates
//! collect [`Element`]s from the accessibility API, ask this crate for hint
//! labels, draw them, and report the typed keys back through [`HintSet`].

pub mod appearance;
pub mod apps;
pub mod color;
pub mod config;
pub mod context;
pub mod element;
pub mod hints;
pub mod hotkey;
pub mod i18n;
pub mod profile;
pub mod raster;
pub mod scroll;
pub mod settings;
pub mod shell;
pub mod single;
pub mod theme;
pub mod typing;

pub use appearance::{Appearance, LabelMetrics};
pub use apps::{AppEntry, AppFilter, AppSort, BoundedCache};
pub use color::Rgb;
pub use config::{Config, Loaded};
pub use context::{SiteTracker, Ticket};
pub use element::{dedupe_by_rect, dedupe_near, fingerprint, Element, Rect, Role};
pub use hints::{
    generate_labels, validate_alphabet, AlphabetError, HintSet, MatchState, MAX_ALPHABET_LEN,
    MIN_ALPHABET_LEN,
};
pub use hotkey::{Hotkey, HotkeyError, Key, OEM_KEYS};
pub use i18n::{Language, LanguagePreference, Message};
pub use profile::{
    is_browser, normalize_exe, parse_site_input, AppMatch, Matcher, ProcessInfo, Profile, Resolved,
    SiteError, SiteInfo, SiteMatch,
};
pub use scroll::{
    indicator_key, Delta, IndicatorState, IndicatorTimer, ScrollAction, ScrollDelivery, ScrollKeys,
    ScrollSettings, Scroller,
};
pub use settings::{Overrides, Settings, TypingProtection};
pub use theme::ThemeMode;
pub use typing::{
    always_typing, classify_focus, classify_single_focus, secure_context,
    should_swallow_scroll_key, watchdog_expired, FocusControl, FocusDetails, FocusKind, KeyPress,
    PauseReason, ScrollKeyContext, TypingGuard, Writability,
};
