//! Embeds the Caxi icon, version information and the Windows application
//! manifest into `caxi.exe`.
//!
//! The icon and the manifest are mandatory: if they cannot be embedded the
//! build fails instead of silently producing an executable without them.
//!
//! The manifest (`assets/caxi.manifest`) declares `asInvoker`: Caxi runs with
//! the normal privileges of the user and never asks for elevation.

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    println!("cargo:rerun-if-changed=../../assets/caxi.ico");
    println!("cargo:rerun-if-changed=../../assets/caxi.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/caxi.ico");
    // The assembly version in the manifest always follows Cargo's version.
    let manifest = include_str!("../../assets/caxi.manifest").replace("@VERSION@", VERSION);
    res.set_manifest(&manifest);
    res.set("ProductName", "Caxi");
    res.set("FileDescription", "Keyboard Navigation Tool for Windows");
    res.set("FileVersion", VERSION);
    res.set("ProductVersion", VERSION);
    res.set("OriginalFilename", "caxi.exe");
    res.set("InternalName", "caxi");
    res.set(
        "LegalCopyright",
        "Copyright (c) 2026 Clickless contributors. MIT License.",
    );
    res.set("Comments", "https://github.com/RyanBarreto/Caxi");
    if let Err(e) = res.compile() {
        panic!("could not embed the Windows resources (icon, version, manifest): {e}");
    }
}
