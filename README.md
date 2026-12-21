<p align="center"><img src="assets/caxi-256.png" alt="Caxi logo" width="128"></p>

<h1 align="center">Caxi</h1>

<p align="center"><strong>Keyboard navigation for every Windows application, not just the browser.</strong></p>

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases"><img alt="Latest version" src="https://img.shields.io/github/v/release/RyanBarreto/Caxi?include_prereleases&label=version&color=3F8A3A"></a>
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-555">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-555"></a>
</p>

Press a global shortcut and short labels appear over everything clickable in the
active window (and the taskbar). Type a label and the element is activated.
Turn on scroll mode and scroll pages, documents and lists with `J K H L`.
Think Vimium-C for the whole desktop, driven by Microsoft UI Automation.

> **Status:** Caxi is currently in pre-alpha and has been manually tested on a real Windows machine. Development is ongoing, and some applications may still have compatibility issues.

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases/latest"><img alt="Download Caxi for Windows" src="https://img.shields.io/badge/Download%20Caxi%20for%20Windows-caxi.exe-3F8A3A?style=for-the-badge"></a>
</p>

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases/latest">Latest release</a> ·
  <a href="https://github.com/RyanBarreto/Caxi/releases">All releases</a>
</p>

<p align="center"><strong>English</strong> · <a href="README.pt-BR.md">Português (Brasil)</a></p>

## Quick install

You do not need to know how to program, and you do not need a GitHub account.

1. Open the [latest release](https://github.com/RyanBarreto/Caxi/releases/latest) page.
   (If GitHub shows a list of releases instead, open the one at the top: it is the newest.)
2. Scroll down to the **Assets** section.
3. Download the file named **`caxi-vX.X.X.exe`** (for example `caxi-v2.0.3.exe`).
4. Save it in a folder you will keep, such as `C:\Tools\Caxi`. If you plan to start Caxi
   with Windows, do not leave it in *Downloads* or on the Desktop, where it may get moved or deleted.
5. Double-click the file to run it. A settings window opens and an icon appears in the system tray.
6. In any other application, press **Ctrl+Alt+F** to start.

An ordinary user only needs the `.exe` file. There is no installer: the program runs directly.
You do **not** need to:

- install Rust or Visual Studio,
- download the source code,
- use GitHub Actions,
- run it as administrator.

The executable is not digitally signed yet, so Windows SmartScreen may show a
warning ("Windows protected your PC") the first time you run it. If you downloaded it from
this repository's Releases page and want to continue, choose **More info**, then **Run anyway**.

Files you will find in a release:

| File | Purpose |
|---|---|
| `caxi-vX.X.X.exe` | Ready-to-use application for Windows |
| `caxi-source-vX.X.X.zip` | Source code for developers |
| Source code (zip/tar.gz) | Source code generated automatically by GitHub |

To uninstall, quit Caxi from its tray icon and delete the `.exe`. If you enabled
*Start with Windows*, untick it first. Your settings live in `%APPDATA%\Caxi`.

## First steps

1. Run `caxi.exe`: the settings window appears and an icon is added to the system tray.
   Closing the window keeps Caxi running in the tray.
2. Switch to another program (a browser, File Explorer, Settings...) and press **Ctrl+Alt+F**.
3. Type the letters shown over the element you want. **Backspace** erases a letter and
   **Esc** cancels. Hold **Shift** while completing a label to right-click instead.
4. Press **Ctrl+Alt+T** to label only the taskbar, even with another program in front.
5. Press **Ctrl+Alt+S** to turn scroll mode on or off, then scroll with `J K H L`.

## Main features

- Hint labels over buttons, links, tabs, menu items, fields and check boxes.
- Taskbar support: the Start and Search buttons, pinned and open apps, tray and hidden icons, clock, quick settings, notifications and task view. One taskbar per monitor, auto-hide, per-monitor DPI. After a taskbar item opens a flyout (hidden icons, quick settings...), the flyout is labelled automatically.
- Keyboard scroll mode: continuous, smooth, optional acceleration; the on-screen indicator hides itself after 1-10 s (default 3 s, optional).
- Light, dark or follow-the-system interface theme, independent of the label colours.
- Fully customisable label appearance with real per-pixel transparency and a live preview.
- Profiles per application and per website, with inheritance, import and export.
- Settings window in Brazilian Portuguese, tray icon, autostart, single instance.
- No telemetry, no network access, no services, no administrator rights. The executable is under 8 MB.

## Default shortcuts

| Shortcut | Action |
|---|---|
| **Ctrl+Alt+F** | Show hint labels in the active window (and the taskbar, if enabled) |
| **Ctrl+Alt+T** | Show hint labels on the taskbar only |
| **Ctrl+Alt+S** | Turn scroll mode on or off |
| **Shift** while completing a label | Right-click the element instead of a normal click |
| **Backspace** / **Esc** | Erase a letter / cancel |

All shortcuts can be changed in the settings window (globally or per profile). On
keyboards where `Ctrl+Alt+letter` collides with AltGr (such as ABNT2), Caxi warns about it.

## Scroll mode

| Key | Action |
|---|---|
| **Ctrl+Alt+S** | Turn the mode on or off |
| `J` / `K` | Scroll down / up |
| `H` / `L` | Scroll left / right |
| `1` `2` `3` `4` | Slow (0.5x) / normal (1x) / fast (2x) / very fast (4x) |
| `N` | Next scrollable area (pages with several areas) |
| `Esc` | Leave the mode |

Holding a key scrolls continuously and releasing it stops at once. Every key and
speed is configurable, as are smoothing, progressive acceleration, maximum speed,
sensitivity and horizontal/vertical scrolling. The mode's keys do not get in the
way of typing: they are ignored while Ctrl, Alt, Shift or Win is held, and they pause
by themselves when a text field has the focus.

## Customisation

- **Appearance:** background, text and border colours and opacities (independently),
  font size and weight, padding, corner radius, a colour picker plus HEX field, a live
  preview and a *Testar na tela* button that shows real labels over your desktop.
- **Theme:** the settings window can follow Windows, or be light or dark.
- **Letters:** the alphabet used for labels can be changed (and is validated) in the settings.
- **Where things are stored:** `%APPDATA%\Caxi\config.toml` (log in `caxi.log`). Settings
  from earlier versions keep loading. If a `%APPDATA%\Clickless\config.toml` exists (Caxi
  was formerly called Clickless), it is imported once and never modified.

## Profiles per application and website

In **Perfis** you can create, edit, duplicate, delete, import and export profiles. The
priority is **site > application > global**, and a profile only overrides what you tick as
*Personalizar*; everything else is inherited.

- A profile can change the appearance, the letters, the label size, the shortcuts, the
  scroll speeds and behaviour, or turn Caxi off in that context.
- **Application profiles** match the executable name (optionally the window title and class).
- **Site profiles** match the address read from the browser's address bar through UI
  Automation (Chrome, Edge, Firefox, Brave, Opera, Vivaldi...), never from the window title
  alone. They work by domain (subdomains included) and path prefix (`reddit.com` + `/r/rust`).
- Ready-made templates: File Explorer, Chrome, Edge, Firefox, YouTube, Reddit, GitHub.

## Compatibility and known limitations

- **The Start menu is not supported by Caxi, on purpose.** Windows already lets you use it by
  keyboard (open it with the Windows key, or with Caxi's label on the taskbar's Start button,
  then use the arrow keys and type to search). While the Start menu has the focus, Caxi's
  label shortcut and scroll mode do nothing, and Caxi does not interfere with the menu.
- Labels over the Windows Search flyout are best-effort and may be incomplete.
- Windows of programs **run as administrator** cannot be read or controlled by a normal
  Caxi (a Windows limitation, UIPI).
- Per-application shortcuts apply to **applications**, not **websites**: Windows registers one
  global shortcut at a time and cannot tell which site you are on. Site profiles inherit the
  browser profile's shortcuts.
- Reading the address depends on the browser exposing its address bar to accessibility;
  without it Caxi uses the application profile. There is no browser extension.
- The automatic scroll pause in text fields is checked about every 0.5 s.
- The preview inside the settings window uses the egui font (exact colours and opacities,
  slightly different glyphs); *Testar na tela* shows the real result.
- UWP apps appear as `ApplicationFrameHost.exe` for profile purposes.
- Some applications do not expose their elements well to accessibility tools and may be
  only partly labelled. See [docs/compatibility.md](docs/compatibility.md) and, if you find
  one, please open an issue with the *App compatibility report* template.

The manual test checklist is in [docs/testing-windows.md](docs/testing-windows.md).

## Building from source (for developers)

You only need this if you want to modify Caxi. To simply use it, see [Quick install](#quick-install).

Requirements: Windows 10 22H2 or 11, [Rust](https://rustup.rs) 1.95+ (the
`stable-x86_64-pc-windows-msvc` toolchain) and the Visual Studio Build Tools with
"Desktop development with C++" (`rustup` guides you through it).

```powershell
git clone https://github.com/RyanBarreto/Caxi.git
cd Caxi
cargo test --workspace      # optional
cargo build --release       # produces target\release\caxi.exe
.\target\release\caxi.exe
```

Shortcut: `cargo run --release -p caxi`. The executable is self-contained (it only uses
Windows DLLs); the icon and version information are embedded at build time
(`crates/caxi/build.rs`, `assets/caxi.ico`).

Checks used during development:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

The platform-independent logic is covered by automated tests (152 when run on Linux). To
regenerate the icons from `assets/caxi-original.png`:
`python tools/generate_icons.py` (Pillow, NumPy, SciPy).

The CI workflow (`.github/workflows/ci.yml`) runs the checks on Linux and Windows and
uploads a `caxi-windows-x64` build as an Actions artifact. That artifact is meant for
developers; regular users should use the release download above.

## Project structure

| Path | Contents |
|---|---|
| `crates/core` | Pure logic: hints, hotkeys, configuration, profiles, scroll state machine, rasteriser |
| `crates/platform-windows` | Engine thread, UI Automation, layered overlay, keyboard hooks, tray |
| `crates/caxi` | The egui settings application and the build script that embeds the icon |
| `assets`, `tools/generate_icons.py` | Logo and icons, and the script that generates them |
| `docs` | [Architecture](docs/architecture.md), [Windows tests](docs/testing-windows.md), [Compatibility](docs/compatibility.md) |

More: [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE).
