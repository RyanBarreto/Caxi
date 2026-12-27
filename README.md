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
3. Download the file named **`caxi-vX.X.X.exe`** (for example `caxi-v2.0.9.exe`).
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
warning ("Windows protected your PC") the first time you run it. Before continuing,
[verify the download](#verify-your-download) (it takes a minute). If it matches and you
downloaded it from this repository's Releases page, choose **More info**, then **Run anyway**.
Why this happens, and why it is not the same as an antivirus detection, is explained in
[Security and privacy](#security-and-privacy).

Files you will find in a release:

| File | Purpose |
|---|---|
| `caxi-vX.X.X.exe` | Ready-to-use application for Windows |
| `SHA256SUMS.txt` | SHA-256 checksums of the files above, to verify your download |
| `caxi-source-vX.X.X.zip` | Source code for developers |
| Source code (zip/tar.gz) | Source code generated automatically by GitHub |

To uninstall, quit Caxi from its tray icon and delete the `.exe`. If you enabled
*Start with Windows*, untick it first. Your settings live in `%APPDATA%\Caxi`.

## First steps

1. Run `caxi.exe`: the settings window appears and an icon is added to the system tray.
   Closing the window keeps Caxi running in the tray.
2. Switch to another program (a browser, File Explorer, Settings...) and press **Ctrl+Alt+F**.
3. Type the letters shown over the element you want. **Backspace** erases a letter and
   **Esc** cancels. Hold **Shift** (configurable in Shortcuts) while completing a label to hold the right mouse button.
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
- No telemetry, no network access, no services, no administrator rights. The executable is under 8 MB. See [Security and privacy](#security-and-privacy).

## Default shortcuts

| Shortcut | Action |
|---|---|
| **Ctrl+Alt+F** | Show hint labels in the active window (and the taskbar, if enabled) |
| **Ctrl+Alt+T** | Show hint labels on the taskbar only |
| **Ctrl+Alt+S** | Turn scroll mode on or off |
| **Shift** (configurable) while completing a label | Press the right button and hold it until you release the key |
| **Backspace** / **Esc** | Erase a letter / cancel |

All shortcuts can be changed in the settings window (globally or per profile). On
keyboards where `Ctrl+Alt+letter` collides with AltGr (such as ABNT2), Caxi warns about it.

### Single-key shortcuts

Each global shortcut can be one key: letters (and Ç), digits, the numeric keypad and its
operators, punctuation and accent keys, F1-F24, Space, Enter, Tab, Esc, Backspace, Insert,
Delete, Home, End, Page Up/Down, arrows, Caps Lock, Num Lock, Scroll Lock, Pause, and
**Ctrl**, **Alt**, **Shift** (either side, or one side only) tapped on their own.
Symbols that need Shift or AltGr are stored as the real chord (`Shift+1`, `AltGr+Q`).
Click **Change…**, press the key, then **Confirm**.

**Typing protection** (global or per profile) has three modes: *Smart* (default), *Always
active* (also acts in ordinary text fields; passwords, terminals and unidentified places stay
protected) and *Turn single-key shortcuts off*.

- In Smart mode, terminals, code editors, Excel, Discord, WhatsApp, Telegram, Slack, Teams,
  Steam, the Start menu and Search always count as typing.
- Right after a click or another key, a single key may simply be typed. Press it again.
- Games have no text field, so the key *is* taken there. Disable Caxi in a profile for them.
- The right Alt of AltGr keyboards acts only if chosen as "Right Alt", on a lone tap.
- Lone Ctrl, Alt and Shift are off while Sticky Keys is on.
- Keys from remappers, the on-screen keyboard or remote control never trigger.
- With Num Lock off, the keypad sends navigation keys.
- **Alt alone:** Caxi presses the unassigned key code `0xE8` to keep the menu bar closed.

Not yet tested on real Windows. If an app reports its focus wrongly, use a combination.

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

## Languages

The interface is available in **Português (Brasil)**, **English (United States)** and **Español**.

- **Automatic detection.** By default (`language = "auto"`) Caxi reads the Windows display language at every start, offline and without elevation. Any Portuguese variant gives Português (Brasil), any English variant English, any Spanish variant Español. If no preferred language is supported, or Windows cannot be read, English is used.
- **Choosing by hand.** *General → Language*. The change applies at once and is saved. A manual choice always wins over Windows.
- **Back to automatic.** Choose *Automatic (Windows)* in the same menu.
- **Contributing translations.** See [docs/TRANSLATING.md](docs/TRANSLATING.md).

## Profiles per application and website

**Create an application profile:** *Perfis* > **+ Adicionar perfil** > **Aplicativo**. Pick the
program from the list (search by friendly or executable name), or use **Procurar…** to choose any
`.exe`, including portable programs. Nothing is run. Customise it and click **Aplicar**.

**Create a website profile:** **+ Adicionar perfil** > **Site**. Type or paste an address
(`youtube.com`, `https://github.com/user`), or press **Usar site atual**. Choose the whole site or
only that path and the pages below it, with or without subdomains. Click **Aplicar**.

**Automatic activation:** profiles follow the window in front, and in browsers also tab switches and
navigation. No restart and no manual selection. The active profile is shown in the settings window
and in the tray menu.

**Priority:** website with a path (the longest wins) > website by domain > application > global.
Between equal targets, the first in the list wins and the list shows a warning.

**Inheritance:** a profile changes only what you tick as *Personalizar*; the rest comes from the
layers below. The global settings are never modified by a profile. At most one website profile
applies at a time (two website profiles do not stack).

**Browsers:** Chrome, Edge, Firefox, Brave, Opera, Vivaldi, Chromium, LibreWolf, Zen, Waterfox and
Arc are recognised. Detection was designed for Chromium-based browsers and Firefox and has **not yet
been verified on real Windows in 2.0.5**; see [docs/testing-windows.md](docs/testing-windows.md).

**Privacy of site detection:** the address bar is read through UI Automation only while a browser is
in front and at least one website profile is enabled (or once, when you press *Usar site atual*).
The address stays in memory: it is not logged, stored or sent anywhere. Only the rules you create
are saved. A program picked from the list also saves its full path (for the icon) in
`config.toml`; exported profile files leave it out.

## Compatibility and known limitations

- **The Start menu is not supported by Caxi, on purpose.** Windows already lets you use it by
  keyboard (open it with the Windows key, or with Caxi's label on the taskbar's Start button,
  then use the arrow keys and type to search). While the Start menu has the focus, Caxi's
  label shortcut and scroll mode do nothing, and Caxi does not interfere with the menu.
- Labels over the Windows Search flyout are best-effort and may be incomplete.
- Windows of programs **run as administrator** cannot be read or controlled by a normal
  Caxi (a Windows limitation, UIPI).
- Per-application shortcuts apply to **applications**, not **websites**: website profiles inherit
  the browser profile's global shortcuts.
- Reading the address depends on the browser exposing its address bar to accessibility. When it
  is hidden (full screen, kiosk or app mode) or while you are typing in it, Caxi uses the
  application profile. There is no browser extension.
- A tab switch is normally noticed within a fraction of a second; a page that changes its address
  without changing its title can take about 1 s.
- Text typed into the address bar and left there without pressing Enter may be read as the current
  address until you press Esc.
- While website profiles are enabled, browsers switch on their accessibility support, which can
  cost them some memory and CPU.
- The automatic scroll pause in text fields is checked about every 0.5 s. When scroll mode starts, and whenever Caxi cannot tell what has the focus, keys pass through to the application until a confirmed answer arrives. Right after you click into a text field, a mode key can still be consumed for up to ~0.5 s.
- The preview inside the settings window uses the egui font (exact colours and opacities,
  slightly different glyphs); *Testar na tela* shows the real result.
- UWP apps appear as `ApplicationFrameHost.exe` for profile purposes, and Microsoft Store apps
  may be missing from the application list until they are open.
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
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo audit                 # cargo install cargo-audit
cargo build --release --locked -p caxi --target x86_64-pc-windows-msvc
```

On Windows, `scripts\build-local.ps1` checks the prerequisites, runs all of the above except
`cargo audit` and writes `dist\caxi-v2.0.9.exe` with its SHA-256:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-local.ps1
```

Details (in Portuguese): [docs/windows-local-build.md](docs/windows-local-build.md).

The platform-independent logic is covered by automated tests (172 when run on Linux). To
regenerate the icons from `assets/caxi-original.png`:
`python tools/generate_icons.py` (Pillow, NumPy, SciPy).

The CI workflow (`.github/workflows/ci.yml`) runs the checks on Linux and Windows, audits
the dependencies weekly, and uploads a `caxi-windows-x64` build as an Actions artifact. That
artifact is meant for developers; regular users should use the release download above.
Official releases are built only by `.github/workflows/release.yml` from a version tag.

## Security and privacy

Caxi is open source so you can check what it does. This section explains it in plain terms.

### Why Caxi uses keyboard and automation APIs

Caxi has to do three things that Windows only allows through these APIs, the same ones used
by screen readers, hotkey tools and other accessibility software:

- **UI Automation** to find the buttons, links and fields in the active window, so labels can
  be placed over them and the right one activated.
- **A temporary low-level keyboard hook**, installed *only* while hint mode or scroll mode is
  active, so the letters you type to choose a label are not also delivered to the program
  underneath. It is removed when you finish, press Esc or switch windows. **Hint mode** also
  ends after 20 seconds without input (90 seconds at most). **Scroll mode has no time limit**
  (it is meant for continuous use) and ends with Esc, its shortcut or a window switch. In both
  modes the hook stops swallowing keys if Caxi itself stops responding.
- **`SendInput`** to click an element that offers no accessible action, to send mouse-wheel
  events in scroll mode, and to reveal an auto-hidden taskbar (it sends the fixed key
  combination Win+T). With Alt as a single-key shortcut it also sends the unassigned key
  code `0xE8`. No other keys are injected.

- **Only if you choose a single-key shortcut:** low-level keyboard and mouse hooks that stay
  installed while Caxi is on, because `RegisterHotKey` would take that key away from every
  text field. They keep which keys are down right now, nothing else.

Combination shortcuts and F1-F11/F13-F24 use `RegisterHotKey`. Caxi never asks
for administrator rights: its manifest requests normal user privileges.

### How keyboard events are handled

- Keystrokes are **not stored, not logged and not sent anywhere**. The hook only reacts to
  hint letters, Backspace and Esc (hint mode) or to the keys bound to scroll actions (scroll
  mode), or to a configured single key. Every other key passes straight through.
- The letters typed so far live in memory only for the few seconds of a hint session.
- `caxi.log` records start-up, errors and the *method* used to activate an element. Since 2.0.4 it
  no longer records element names, which could include file names or message subjects.
- Caxi has no network code: it does not connect to the internet, and the executable imports
  no networking libraries. There is no telemetry and no update check.
- The only things Caxi writes are `%APPDATA%\Caxi` (settings and log), files you choose in
  the import/export dialogs, and, only if you turn on *Start with Windows*, one value under
  `HKCU\...\Run`.

A full review is in [docs/security-audit.md](docs/security-audit.md).

### Verify your download

Each release includes `SHA256SUMS.txt`. Compare the hash of the file you downloaded with it.

```powershell
Get-FileHash .\caxi-v2.0.9.exe -Algorithm SHA256
# compare the Hash value with the line for caxi-v2.0.9.exe in SHA256SUMS.txt
```

Releases are built from the tagged source by GitHub Actions, which also publishes a signed
build-provenance attestation. If you have the [GitHub CLI](https://cli.github.com/), you can
check that the file really came from this repository's workflow:

```powershell
gh attestation verify .\caxi-v2.0.9.exe --repo RyanBarreto/Caxi
```

A matching hash proves the file is the one the maintainers published; it does not by itself
prove the software is harmless. That is what the open source code and the audit are for.

### Antivirus detections vs. the SmartScreen warning

These are two different things:

- **An antivirus detection** means a security product's engine judged the file malicious or
  suspicious. Some engines use machine-learning guesses based on which Windows functions a
  program calls. A program that hooks the keyboard and simulates input, as any tool of this
  kind must, can trigger such guesses (names ending in `!ml` or "low ml score") even when the
  code is clean. These are called false positives. Reports go to each vendor, and the result
  is theirs to decide.
- **The SmartScreen warning** ("Windows protected your PC") is a *reputation* check. It
  appears for programs that are not signed or that few people have downloaded yet. It does not
  say the file is malicious, only that Windows has not seen it enough. A digital signature
  and time help; Caxi is not signed yet (see [docs/code-signing.md](docs/code-signing.md)).

Please do not disable your antivirus or add exclusions for Caxi. If you are unsure, verify the
download as above or build it yourself from source. To report a vulnerability, see
[SECURITY.md](SECURITY.md).

## Project structure

| Path | Contents |
|---|---|
| `crates/core` | Pure logic: hints, hotkeys, configuration, profiles, scroll state machine, rasteriser |
| `crates/platform-windows` | Engine thread, UI Automation, layered overlay, keyboard hooks, tray |
| `crates/caxi` | The egui settings application and the build script that embeds the icon |
| `assets`, `tools/generate_icons.py` | Logo and icons, and the script that generates them |
| `docs` | [Architecture](docs/architecture.md), [Windows tests](docs/testing-windows.md), [Compatibility](docs/compatibility.md), [Security audit](docs/security-audit.md), [Code signing](docs/code-signing.md), [MSIX / Store](docs/msix-feasibility.md) |

More: [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [Security policy](SECURITY.md)

## License

[MIT](LICENSE).
