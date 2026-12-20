<p align="center"><img src="assets/caxi-256.png" alt="Caxi" width="128"></p>

# Caxi

**Keyboard navigation for every Windows application, not just the browser.**

Press a global shortcut, short labels appear over everything clickable in the
active window (and the taskbar), type a label and the element is activated.
Turn on scroll mode and scroll pages, documents and lists with `J K H L`.
Think Vimium-C for the whole desktop, driven by Microsoft UI Automation.

> Formerly **Clickless**. Old settings are imported automatically.
> **Pre-alpha, Windows only.** The platform-independent logic is covered by
> automated tests (99). The Windows code compiles (cross-check against
> `x86_64-pc-windows-gnu`) and is clippy-clean, but it has **not been run on a
> real Windows machine yet**; see [docs/testing-windows.md](docs/testing-windows.md).

**Full documentation (Brazilian Portuguese): [README.pt-BR.md](README.pt-BR.md).**

## Highlights

- Hint labels over buttons, links, tabs, menu items, fields... Shift while completing a label = right click.
- Taskbar support (Start, search, pinned/open apps, tray + hidden icons, clock, quick settings, notifications, task view), multi-monitor, auto-hide, per-monitor DPI.
- Start menu support (Windows 10/11): label apps, tiles, folders, power/user/settings buttons and search with the menu already open or opened from a taskbar label; labels follow the menu and disappear when it closes.
- Keyboard scroll mode (`Ctrl+Alt+S`, then `J K H L`, speeds `1`-`4` = 0.5x/1x/2x/4x, `Esc` to leave), continuous, smooth, optional acceleration. The on-screen indicator hides itself after 1-10 s (default 3 s, optional).
- Light, dark or follow-the-system interface theme (independent of the label colours).
- Label appearance: independent background/text/border colours and opacities, font size/weight, padding, radius, real per-pixel transparency, live preview.
- Profiles per application and per website (address read through UI Automation, never from the window title), site > app > global priority with per-option inheritance, import/export.
- Settings window in Brazilian Portuguese, tray icon, autostart, single instance. No telemetry, no network, no admin rights.

## Build (Windows)

Rust 1.95+ (MSVC toolchain) and the Visual Studio Build Tools:

```powershell
cargo build --release     # target\release\caxi.exe (icon and version info embedded)
cargo test --workspace
```

## Layout

`crates/core` (pure logic: hints, hotkeys, config, profiles, scroll state machine, rasteriser) ·
`crates/platform-windows` (engine thread, UI Automation, layered overlay, hooks, tray) ·
`crates/caxi` (egui settings app, build script that embeds the icon) ·
`assets` (logo and icons) · `tools/generate_icons.py`.

MIT licensed.
