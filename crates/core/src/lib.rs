//! Platform-independent logic for Clickless.
//!
//! This crate knows nothing about Windows, X11 or Wayland. Platform crates
//! collect [`Element`]s from the accessibility API, ask this crate for hint
//! labels, draw them, and report the typed keys back through [`HintSet`].

pub mod config;
pub mod element;
pub mod hints;

pub use config::Config;
pub use element::{dedupe_by_rect, Element, Rect, Role};
pub use hints::{generate_labels, HintSet, MatchState};
