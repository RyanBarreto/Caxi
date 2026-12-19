//! Embeds the Caxi icon and version information into `caxi.exe`.
//!
//! The icon is mandatory: if it cannot be embedded the build fails instead of
//! silently producing an executable with the default icon.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/caxi.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/caxi.ico");
    res.set("ProductName", "Caxi");
    res.set("FileDescription", "Caxi - navegação pelo teclado");
    res.set("OriginalFilename", "caxi.exe");
    res.set("InternalName", "caxi");
    res.set("LegalCopyright", "MIT License");
    if let Err(e) = res.compile() {
        panic!("could not embed the Windows resources (icon): {e}");
    }
}
