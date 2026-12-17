//! Windows backend. Compiles to an empty crate on other platforms.
//!
//! STATUS: first draft, written without access to a Windows machine.
//! Run `cargo check -p clickless-windows` on Windows and fix any API drift
//! against the `windows` crate version pinned in Cargo.toml.
#![cfg(windows)]

mod overlay;
mod uia;

pub use overlay::pick_hint;
pub use uia::Uia;
