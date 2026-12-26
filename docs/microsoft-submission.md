# Caxi 2.0.4 — false-positive review request for Microsoft (draft)

> **Status: draft. Nothing has been submitted.** Fill in every `<<…>>` field
> with real values from your own build before using this. Submit only a binary
> that was actually detected, built from the exact source described below.
> Check the current submission page and its options yourself before use; this
> draft was prepared offline.
>
> Portal normally used for this: Microsoft Security Intelligence, "Submit a
> file for malware analysis" (<https://www.microsoft.com/wdsi/filesubmission>).
> Choose the option for software developers and "incorrectly detected as
> malware", then paste the text in section 1 into the additional-information
> field and attach the file. The portal may require a Microsoft account.

## 1. Text to paste (short form)

> Caxi is an open-source (MIT) keyboard navigation utility for Windows. It
> draws short letter labels over the clickable controls of the active window
> (found through Microsoft UI Automation) so that a person can click them by
> typing the label, the way Vimium or Homerow work in a browser. It also has a
> "scroll mode" that scrolls with held keys.
>
> My build of version 2.0.4 is detected as `<<Trojan:Win32/Wacatac.H!ml — use the exact name Defender shows>>`.
> I believe this is a false positive. The program contains a temporary
> low-level keyboard hook (`WH_KEYBOARD_LL`) that is installed only while a
> label or scroll session is active, only posts virtual-key codes of the
> session's own keys to its own thread, and never stores, logs or transmits
> keystrokes. It contains no networking code, no persistence by default, no
> process injection and no elevation; it runs as a normal user (manifest
> `asInvoker`). Source code, a security audit and build instructions are in the
> repository below. Please review and, if appropriate, remove the detection.
>
> Repository: https://github.com/RyanBarreto/Caxi — version 2.0.4
> SHA-256 of the submitted file: `<<hash>>`
> Built with: Rust `<<rustc -Vv output>>`, target `x86_64-pc-windows-msvc`, on `<<date>>`.

## 2. Identification

| Field | Value |
|---|---|
| Product | Caxi — "Keyboard Navigation Tool for Windows" |
| Version | 2.0.4 |
| License | MIT |
| Source | https://github.com/RyanBarreto/Caxi |
| Submitted file | `caxi-v2.0.4.exe` |
| SHA-256 of submitted file | `<<fill in: Get-FileHash result>>` |
| SHA-256 of source archive | `<<fill in: hash of caxi-source-v2.0.4.zip, or the published source zip>>` |
| Toolchain | `<<rustc -Vv>>` (Rust MSVC, `x86_64-pc-windows-msvc`, static CRT) |
| Detection name and date | `<<exact name from Windows Security → Protection history>>`, `<<date>>` |
| Defender engine / signature versions | `<<Windows Security → Settings → About>>` |
| Code signature | None at the time of writing |
| Submitter contact | `<<name, e-mail>>` |

**History of detections observed by the maintainer** (for context only; the
maintainer reports two classifications for v2.0.4 preview builds):
`Trojan:Win32/Wacatac.B!ml` on an earlier v2.0.4 build and
`Trojan:Win32/Wacatac.H!ml` on a v2.0.4 build made with the **MinGW** (GNU)
toolchain (`-UNOFFICIAL-mingw-build`). The MinGW executable is **not** the file
being submitted and is not an official release; the file in this request is the
MSVC build described above. The currently published release is v2.0.2.
`<<Correct this paragraph if it does not match what you observe.>>`

## 3. Why the program legitimately uses these Windows features

Each item can be checked in the source; paths are relative to the repository.

| Behavior a scanner may notice | Why it exists | Constraints in the code |
|---|---|---|
| `SetWindowsHookExW(WH_KEYBOARD_LL)` — `crates/platform-windows/src/keyhook.rs` | While the user types a label (or holds a scroll key), those keys must not also reach the application underneath. Windows offers no other way to intercept them. | Installed only during a session and removed when it ends (Drop). Callback only posts a message to Caxi's own thread; it stores no key values. Hint mode swallows only hint letters, Backspace and Esc and ends after 20 s idle (90 s at most). Scroll mode swallows only the keys bound to scroll actions, never with Ctrl/Alt/Shift/Win held, and passes keys through whenever a text field might have the focus or when Caxi's own thread stops responding (3 s watchdog). At most one hook exists at a time. |
| `RegisterHotKey` | Global shortcuts (default Ctrl+Alt+F, Ctrl+Alt+S, Ctrl+Alt+T). | Does not read other keys. |
| `SendInput` — `uia.rs`, `scrollmode.rs`, `taskbar.rs` | A mouse click on an element that offers no accessible action; mouse-wheel events for scroll mode; and a fixed `Win+T` combination (four events) to reveal an auto-hidden taskbar. | No text or other keys are ever synthesized. Each use is triggered by an explicit user action. |
| UI Automation (`IUIAutomation`) | Finds the buttons, links and fields to label — the same API used by screen readers. | Caxi reads control types, names and rectangles. It reads no field values, except the browser address bar to find the site's host name for per-site profiles. |
| Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` — `autostart.rs` | Optional "Start with Windows". | **Off by default**; only the current user's key; the value points to the running Caxi. |
| Window with no console, tray icon, overlay windows | A background utility with on-screen labels. | Standard GUI program (`windows_subsystem = "windows"`), one instance guard (a named mutex). |
| Launching `explorer.exe` | "Open folder" button for the configuration folder. | Absolute path `%SystemRoot%\explorer.exe`; no other process is started. |

## 4. What the program does not do (verified in the source)

* **No network access.** No socket, HTTP, DNS or update code in the project's
  crates; the Windows dependency graph (`cargo tree --target x86_64-pc-windows-msvc`)
  contains no networking crate.
* **No keystroke recording.** Key values are not stored, logged or sent.
  `caxi.log` records events such as "scroll mode started", never keys, window
  titles, element names or URLs.
* **No clipboard access, no screen capture.**
* **No elevation.** `assets/caxi.manifest` requests `asInvoker`.
* **No persistence unless the user turns it on.**
* **No code injection** into other processes, no `LoadLibrary` of external
  files, no dynamic API resolution, no packing, no obfuscation.
* **No embedded or downloaded payload.**

## 5. How the reviewer can reproduce the file

1. Obtain the source: <https://github.com/RyanBarreto/Caxi>, version 2.0.4
   (`<<tag or commit>>`), or the archive whose hash is given above.
2. Install Visual Studio Build Tools (C++ workload) and Rust stable (≥ 1.95) for
   `x86_64-pc-windows-msvc`.
3. `cargo build --release --locked -p caxi`. The exact steps are in
   `docs/windows-local-build.md`. The release profile is `opt-level = "s"`,
   thin LTO, `strip = true`; `.cargo/config.toml` links the C runtime statically.
4. Compare behavior with `docs/security-audit.md` and `docs/security-audit-v2.md`.

Dependencies are pinned in `Cargo.lock` (283 crates). `cargo audit` reported no
vulnerabilities and no warnings against 1,667 RustSec advisories on 2026-12-21.

## 6. Things stated honestly

* The program contains a low-level keyboard hook, `SendInput` and global
  hotkeys. Those are the features a heuristic classifier tends to weigh, and
  they cannot be removed without removing the product's function. No behavior
  was changed to influence the classification.
* The binary is not code-signed. Signing is planned (`docs/code-signing.md`).
* The maintainer has **not** tested this build on a clean Windows machine other
  than their own, `<<update after testing>>`.

## 7. Checklist before submitting

- [ ] The file is the MSVC build made from the exact source above, not the MinGW preview.
- [ ] It is actually detected on your machine (name and date noted).
- [ ] SHA-256 values filled in; they match the file you upload.
- [ ] You did not pack, compress with a custom packer, modify or sign the file after hashing it.
- [ ] You uploaded only to the Microsoft submission page. Do not send the file to any other service.
- [ ] You kept the submission ID shown by the portal, to follow up on it.
