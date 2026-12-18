# Contributing

Thanks for helping! Issues, app-compatibility reports and PRs are all welcome.

## Setup

1. Install Rust 1.95 or newer via [rustup](https://rustup.rs). On Windows also install the Visual Studio Build Tools (C++ workload); `build.rs` embeds the icon with `winresource`.
2. `cargo test --workspace` should pass on any OS.
3. Windows code only compiles on Windows: `cargo check -p caxi-windows` (or, from another OS, add `--target x86_64-pc-windows-gnu`).

## Before opening a PR

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Guidelines

- Put anything that does not touch the OS in `crates/core` and add unit tests.
- Platform crates should stay thin: collect elements, draw, send input.
- Keep `unsafe` small and commented.
- Small, focused PRs are easier to review. Open an issue first for big changes.

## Reporting app compatibility

Open an issue using the "App compatibility" template, or edit
`docs/compatibility.md` directly. Include OS version, app version, and whether
hints appeared, clicked correctly, or missed elements.

## Licensing

By contributing you agree your work is released under the MIT license. If you
adapt code from another project, make sure its license allows it and keep the
original copyright notice.
