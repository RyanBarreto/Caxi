# Clickless

**Keyboard navigation for every app, not just the browser.**

Press a global shortcut, small letter labels appear over every clickable thing
in the active window, type the letters, and that element is activated. Think
[Vimium-C](https://github.com/gdh1995/vimium-c), but for the whole desktop:
instead of a web page's DOM, Clickless reads the operating system's
accessibility tree (Microsoft UI Automation on Windows).

> **Status: pre-alpha, Windows only.**
> The platform-independent logic is covered by unit tests (36 tests). The
> Windows code compiles and passes `clippy -D warnings` when cross-checked for
> `x86_64-pc-windows-gnu`, but **it has not been run on a real Windows machine
> by its author yet.** Treat everything that touches the OS (hotkey, overlay,
> tray, UI Automation) as untested until the checklist in
> [docs/testing-windows.md](docs/testing-windows.md) has been completed.

## Features

- Graphical settings window (egui), no terminal needed.
- Configurable global shortcut, captured by pressing it (conflicts and unsafe
  combinations are rejected; the shortcut is genuinely registered with Windows).
- Configurable label alphabet (default `asdfghjkl`), validated.
- Optional "Start with Windows" (off by default, per-user, no admin rights).
- Runs in the background with a system-tray icon (open settings, enable /
  disable, quit). Closing the window keeps it running.
- Settings persist in `%APPDATA%\Clickless\config.toml`.
- Activates elements through accessibility patterns (Invoke, Toggle,
  SelectionItem, ExpandCollapse, LegacyIAccessible), falls back to keyboard
  focus, and optionally to a real mouse click. The last action taken is shown
  in the window, so you can always see *how* an element was activated.

## Supported systems

| System | Status |
|---|---|
| Windows 10 22H2 (64-bit) | Target. Not yet verified. |
| Windows 11 (64-bit) | Target. Not yet verified. |
| Linux, macOS | Not implemented. The `core` crate is OS-independent to make it possible later. |

## Get it

**Download a build** (no Rust needed): open the *Actions* tab on GitHub, pick
the latest successful *CI* run, and download the `clickless-windows-x64`
artifact. Windows SmartScreen may warn because the executable is unsigned.

**Or build it** with [Rust](https://rustup.rs) 1.95 or newer:

```powershell
git clone https://github.com/RyanBarreto/Universal-keyboard-navigation
cd Universal-keyboard-navigation
cargo run --release -p clickless
```

## Using it

1. Start `clickless.exe`. The settings window opens and a tray icon appears.
2. Click into any other program and press **Ctrl+Alt+F** (default).
3. Type the letters shown over an element to activate it.
   **Backspace** removes the last letter, **Esc** (or pressing the shortcut again) cancels.
   Any other key (Tab, Enter, arrows…) also cancels and is passed to the app.
4. Close the window to leave Clickless running in the tray. Use the tray icon
   to reopen settings or quit.

Logs are written to `%APPDATA%\Clickless\clickless.log`.

### Command line

`clickless.exe --background` starts hidden in the tray (this is what "Start
with Windows" registers).

## Configuration file

```toml
alphabet = "asdfghjkl"        # letters/digits only, 4-36 unique characters
hotkey = "Ctrl+Alt+F"         # Ctrl/Alt/Shift/Win + one key
enabled = true
start_with_windows = false
synthetic_click_fallback = false
```

Invalid values are repaired individually; a damaged file is kept as `config.toml.bad`.

## Known limitations

- Windows blocks a normal process from automating **elevated (administrator)** windows.
- Only the **active window** is scanned. Context menus and pop-ups that are
  separate windows are not included.
- Apps that draw their own UI (games, some Java/custom-rendered apps) expose little or nothing.
- Chromium/Electron apps build their accessibility tree on demand; the first
  scan right after opening such an app may find fewer elements.
- On layouts that use AltGr (e.g. Brazilian ABNT2), `Ctrl+Alt+<letter>` can
  steal characters typed with AltGr. The settings window warns about this.
- Hint labels are typed with the letters/digits `A-Z 0-9`; the alphabet cannot contain accents or `ç`.
- A grid/fallback mode for apps without accessibility support is not implemented yet.

## Project layout

```
crates/core/              OS-independent: hint labels, hotkey model, config, element model
crates/platform-windows/  engine thread: hotkey, UI Automation, overlay, key hook, tray, autostart
crates/clickless/         the application: egui settings window, config store, logging
docs/                     architecture, Windows test checklist, compatibility table
```

See [docs/architecture.md](docs/architecture.md) for design decisions.

## Roadmap

- [x] Core logic with tests
- [x] Windows engine (draft, compiles, awaiting real-world testing)
- [x] Settings GUI, persistence, tray, autostart
- [ ] Verify on Windows 10 22H2 and Windows 11
- [ ] Scan pop-up menus and child windows
- [ ] Grid fallback mode for apps without accessibility
- [ ] Scrolling and text-field helpers
- [ ] Code signing and installer (winget / MSI)
- [ ] Linux (X11, then Wayland)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Testing on real apps and filling in
[docs/compatibility.md](docs/compatibility.md) is the most valuable help right now.

## License

[MIT](LICENSE)
