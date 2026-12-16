# Clickless

**Keyboard navigation for every app, not just the browser.**

Press a hotkey, little letter labels appear over every clickable thing in the
active window, type the letters, and that element is activated. Think
[Vimium-C](https://github.com/gdh1995/vimium-c), but for the whole desktop.
Instead of reading a web page's DOM, Clickless reads the operating system's
accessibility tree.

> **Status: pre-alpha.** The Windows backend is a first draft that has not yet
> been compiled or tested on a real machine. The platform-independent core is
> unit-tested. Expect rough edges. Contributions welcome!

## Platform support

| Platform | Accessibility API | Status |
|---|---|---|
| Windows 10/11 | UI Automation | Draft (MVP in progress) |
| Linux / X11 | AT-SPI2 | Planned |
| Linux / Wayland | AT-SPI2 + portals / layer-shell / libei | Planned (hard, see [architecture](docs/architecture.md)) |
| macOS | AX API | Not planned (see [Vimac](https://github.com/dexterleng/vimac)) |

## Build and run (Windows)

Requires [Rust](https://rustup.rs) 1.75+.

```powershell
git clone https://github.com/YOUR_USER/clickless
cd clickless
cargo run --release -p clickless
```

Then press **Ctrl+Alt+F** in any app. Type a label to activate, **Backspace**
to undo a key, **Esc** to cancel.

Run the tests (any OS): `cargo test --workspace`

## Layout

```
crates/core/              hint labels, element model, config (no OS code)
crates/platform-windows/  UI Automation, overlay window
crates/clickless/         the executable
docs/                     architecture, compatibility table
```

## Roadmap

- [ ] Windows MVP: hotkey, UIA scan, overlay, invoke (draft written)
- [ ] Configuration file and hotkey parsing
- [ ] Performance: UIA cache requests, depth limits
- [ ] Grid / fallback mode for apps without accessibility support
- [ ] Linux X11 backend (AT-SPI2, XTest)
- [ ] Scrolling, focusing text fields, Vimium-style extras
- [ ] Linux Wayland backend
- [ ] Releases: winget, `.deb`, AppImage, AUR

## Known limitations

- Windows cannot automate elevated (administrator) windows from a normal process.
- Apps that draw their own UI (games, some Java/custom-rendered apps) expose little or nothing.
- Electron/Chromium apps may need accessibility enabled to expose their controls.

See [docs/compatibility.md](docs/compatibility.md) for per-app results.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). The most valuable early contribution is
testing on real apps and filling in the compatibility table.

## License

[MIT](LICENSE)
