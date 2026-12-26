# Caxi 2.0.4 security audit

> **Superseded in part by [security-audit-v2.md](security-audit-v2.md)**, an
> independent second review that corrects the statements about hook lifetime
> (the 20 s / 90 s limits apply to hint mode only) and about injected keys
> (a fixed Win+T is injected), and fixes typing-protection findings F-01 to F-05.

Scope: the v2.0.3 source (12,765 lines of Rust in three crates) and its 283
locked dependencies. Method: manual review of every Windows API call in
`crates/platform-windows`, searches for network, process, file, registry and
logging code, inspection of the built executable's import table, and
`cargo audit`. Nothing here was verified on a real Windows machine.

## Summary

| # | Finding | Severity | Status in 2.0.4 |
|---|---|---|---|
| 1 | `caxi.log` recorded the **name of each activated UI element** (could be a file name, message subject or document title) | Low-medium (privacy) | **Fixed**: only the activation method is logged |
| 2 | `Command::new("explorer")` relied on the process search path | Low | **Fixed**: absolute `%SystemRoot%\explorer.exe` |
| 3 | The executable had **no embedded manifest** (no declared execution level, no supported-OS list) | Low (hygiene/trust) | **Fixed**: `asInvoker` + Windows 10/11 manifest |
| 4 | Version resources were incomplete (description in Portuguese, no explicit file/product version, minimal copyright) | Informational | **Fixed** |
| 5 | CI build did not use `--locked`; no dependency audit; no provenance; no checksums | Informational | **Fixed** (see `ci.yml`, `release.yml`) |
| 6 | MSVC builds would depend on the VC++ runtime DLL | Informational | **Mitigated** with a static CRT (`.cargo/config.toml`), untested here |
| 7 | `winit` (the GUI toolkit) imports raw-input and keyboard-state APIs | Informational | **Not changed** (see below) |

`cargo audit` (RustSec database, 1,663 advisories, run on the day of this
release): **0 vulnerabilities, 0 warnings** across 283 crates.

## Keyboard handling (what the user asked to be checked)

- The only keyboard hook is `WH_KEYBOARD_LL` in `keyhook.rs`. It is installed
  **only** while hint mode or scroll mode is active and removed on `Drop`.
  Hint mode ends on: label completed, Esc, a non-hint key, the foreground
  window changing, 20 s without input, or a hard cap of 90 s. Scroll mode has
  **no** idle timeout and **no** hard cap (continuous use is its purpose); it
  ends on its exit key, its toggle shortcut, a window switch (setting, on by
  default), disabling Caxi, or a profile that disables Caxi for the window.
- The callback does no work other than posting a thread message and returning.
  In hint mode it posts the virtual-key code only for hint letters,
  Backspace and Esc; any other key only produces a "cancel" signal (no key
  value) and passes through. In scroll mode it posts an *action code*, only
  for keys bound to a scroll action, and only when no Ctrl/Alt/Shift/Win is
  held and no text field has the focus.
- Modifier keys and injected events always pass through.
- The typed label prefix is an in-memory `String` that lives as long as the
  hint session. No key, character or string typed by the user is written to
  disk, logged, or sent anywhere. There is no clipboard access.
- `RegisterHotKey` is used for the global shortcuts; it does not read other
  keys.
- `GetAsyncKeyState` is used only to read the state of **modifier keys**
  (Ctrl, Alt, Shift, Win) and of the hotkey's own main key still being held.

## `SendInput` and mouse simulation

Used in three places, all initiated by an explicit user action:
a synthetic left/right click at an element's centre when the element exposes no
accessible action (`uia.rs`, restores the cursor position afterwards); mouse
wheel events for scroll mode (`scrollmode.rs`); and a `Win+T` sequence to
reveal an auto-hidden taskbar (`taskbar.rs`). The only injected *keystrokes* are
that fixed Win+T combination (four events); no text or other keys are injected.

## UI Automation

Used read-only to enumerate visible, enabled, interactive elements of the
foreground window and the taskbar, plus the browser address bar (for site
profiles). Element names are held in memory for the hint session. After
this release they are no longer written to the log.

## Privileges, network, files, registry

- No elevation: `asInvoker` manifest, no privilege adjustment, no service.
- No network: no networking crate in the Windows dependency graph, and the
  built executable imports no networking DLL (no Winsock, WinHTTP, WinINet).
  (`tokio` appears in `Cargo.lock` only for non-Windows targets.)
- Files: `%APPDATA%\Caxi\config.toml` (written atomically via a temporary file
  and rename), `caxi.log` (512 KiB cap, rotated once), and files the user
  chooses through native Open/Save dialogs (profile import/export).
- Registry: only `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and only
  when the user turns on *Start with Windows*.
- Child processes: only `explorer.exe` (button *Abrir a pasta*), now with an
  absolute path.

## Why the executable can look suspicious to a heuristic scanner

Not a vulnerability, but relevant to the reported detections. The import table
of a build contains `SetWindowsHookExW`, `GetAsyncKeyState`, `SendInput`,
`RegisterHotKey`, `SetWinEventHook`, and also `GetRawInputData`,
`RegisterRawInputDevices`, `GetKeyboardState` and `GetKeyState`. The last four
come from `winit` (used by the egui settings window), not from Caxi's own
code; `winit` registers raw input without `RIDEV_INPUTSINK`, so it only
receives input while the settings window is focused. That combination of
imports is typical of keyloggers and is the sort of thing generic
machine-learning detections ("`!ml`", "low ml score") score highly. Removing
them would mean replacing the GUI toolkit, which would change the interface,
so it was **not done**. The 2.0.3 binary was also linked with GNU `ld` 2.41
(MinGW) and carried no manifest; official releases are now built with the
MSVC toolchain on GitHub Actions. Whether either change affects any detection
has **not been tested**.

## Residual risk

- A keyboard-hook-based tool will always resemble keylogger code to a
  scanner. Transparency (source, reproducible build, attestation, signing) is
  the mitigation, not hiding the behavior.
- While hint mode is active (a few seconds, visibly, with an overlay), hint
  letters are consumed by Caxi rather than the target application; this is by
  design and bounded by the 20 s idle timeout and the 90 s hard cap. Scroll
  mode is not time-limited; see security-audit-v2.md.
