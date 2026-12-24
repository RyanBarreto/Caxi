//! Keeps the source code and the catalogs in step: every key written in a
//! crate exists, and every catalog key is used somewhere.

use std::collections::BTreeSet;
use std::path::Path;

use caxi_core::i18n::catalog;
use caxi_core::Language;

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("i18n/tests.rs") {
            out.push_str(&std::fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn keys_in_the_code_and_in_the_catalogs_match() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut code = String::new();
    for c in ["core", "platform-windows", "caxi"] {
        sources(&crates.join(c).join("src"), &mut code);
    }
    let known: BTreeSet<&str> = catalog(Language::FALLBACK)
        .keys()
        .map(String::as_str)
        .collect();
    let namespaces: BTreeSet<&str> = known.iter().filter_map(|k| k.split('.').next()).collect();
    // String literals shaped like `namespace.name`.
    let used: BTreeSet<&str> = code
        .split('"')
        .filter(|s| {
            s.split_once('.').is_some_and(|(ns, name)| {
                namespaces.contains(ns)
                    && !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    // file names such as "config.toml" or "caxi.exe"
                    && !["config.toml", "caxi.log", "caxi.exe"].contains(s)
            })
        })
        .collect();
    let unknown: Vec<_> = used.difference(&known).collect();
    assert!(
        unknown.is_empty(),
        "keys missing from the catalogs: {unknown:?}"
    );
    // Looked up through `translate` inside the i18n module itself.
    let unused: Vec<_> = known.difference(&used).collect();
    assert!(unused.is_empty(), "catalog keys never used: {unused:?}");
}
