# Caxi 2.0.4 — second independent security and privacy audit

Scope: the `caxi-source-v2.0.4.zip` source (SHA-256 `91c72801d82efb1a04f7d1746dee0c978efd1e2b504ef9b4e5309e9bbcad400a`),
reviewed without assuming that `docs/security-audit.md` is correct, plus the
revision described below. Version stays **2.0.4**. No commit, publication or
upload was made, and no file was sent to any external service.

## 1. How to read this report

**Classification of each finding**

| Label | Meaning |
|---|---|
| **Confirmed** | Seen in the source code. Reasoning is from reading the code; the behavior was **not** reproduced on Windows. |
| **Potential** | A weakness that the code allows but that I could not show to be reachable. |
| **Hypothesis** | An explanation that fits the facts but has no evidence behind it. |

**Validation levels used in this report** (never mixed up)

| Level | What it proves | What it does not prove |
|---|---|---|
| Unit tests on Linux (`caxi-core`, portable logic) | The decision logic behaves as specified. | Anything about Windows APIs. |
| `cargo check/clippy` for `x86_64-pc-windows-msvc`, run on Linux | The Windows-only code compiles and passes lints. | That it runs, or behaves correctly. No `.exe` was linked or executed. |
| Manual test on real Windows | Behavior. | **Not done. See `docs/testing-windows.md`, section S, for the cases to run.** |

The Windows-target check used a throw-away copy in which `crates/caxi/build.rs`
(icon and manifest embedding, needs Windows resource tools) was replaced by an
empty `main`. The delivered `build.rs` is unchanged.

## 2. Summary of findings

| ID | Severity | Class | Finding | Status |
|---|---|---|---|---|
| F-01 | **Medium** | Confirmed | Race at scroll-mode start: the hook is live before the focus is known | Fixed |
| F-02 | **Medium** | Confirmed | Focus detection fails *open*: UI Automation error, missing UIA, or a hung probe all meant "not typing" | Fixed |
| F-03 | Low | Confirmed (design limit) | Up to ~0.5 s plus probe latency after clicking into a field | **Reduced** in 2.0.7, not closed |
| F-04 | Medium (documentation) | Confirmed | The 20 s / 90 s limits exist only in hint mode, not in scroll mode; the previous audit and README blur this | Docs fixed; behavior intentionally unchanged |
| F-05 | Low–Medium | Confirmed | Settings or site-profile change during scroll mode did not rebind the hook keys, left a stale pause, and did not end the mode when Caxi became disabled for the window; capturing a shortcut did not end a running mode | Fixed |
| F-06 | Low (documentation) | Confirmed | Caxi injects a fixed `Win+T` key combination; the previous audit says no keystrokes are injected | Docs fixed; behavior unchanged |
| F-07 | Low | Potential | Hook could swallow keys with no receiving thread; two hooks could share and corrupt state; a stale "swallowed" flag could eat a key release | Fixed (defense in depth) |
| F-08 | Low | Potential | If the engine thread stalls while a hook is installed, keys keep being swallowed with nobody to consume or cancel the mode | Fixed (3 s watchdog) |
| F-09 | Low | Confirmed | `config.toml` and imported profile files are read with no size limit | **Open** |
| F-10 | Low | Potential | An imported profile can switch the typing protection off or rebind keys for an app (needs an explicit *Aplicar*) | **Open** |
| F-11 | Info | Confirmed | Setting `start_with_windows = true` by editing `config.toml` makes Caxi re-register its own `Run` entry at next start, without using the UI | **Open**, accepted |
| F-12 | Info | Confirmed | Duplicate `#[cfg(windows)]` on one module in `platform-windows/src/lib.rs` | Not changed (no effect) |
| H-01 | — | Hypothesis | `Trojan:Win32/Wacatac.*!ml` detections are machine-learning heuristics reacting to the API profile of the program | Not provable here |

## 3. Detailed findings

### F-01 — Race at scroll-mode start (Medium, Confirmed, Fixed)

*Original behavior (`engine.rs` `on_scroll_toggle`, `keyhook.rs` `install_scroll`).*
`install_scroll` installed the hook with `SCROLL_PASS = false`, the session was
created with `paused_for_typing: false`, and only then was the first UI
Automation probe launched on a worker thread. The probe also read the browser
address and the scroll target before reporting whether a text field had the
focus. Until its answer was processed, the default keys `J K H L 1 2 3 4 N Esc`
were swallowed even if the user was typing in a text field.

*Fix.* A new portable module, `caxi-core/src/typing.rs`:

* `TypingGuard` starts in "unknown". With the protection on, **unknown means
  pass-through**; the hook is installed with `start_paused = true` and keys are
  consumed only after a probe has positively answered "not a text field".
* The first probe now reports the focus **first and on its own**
  (`ProbeOutput::Focus`), before the slower site and scroll-target lookups.
* `should_swallow_scroll_key` is the single decision function used by the hook.

*Tests* (`caxi-core`, run on Linux): `a_new_session_starts_paused_when_protection_is_on`,
`keys_pass_between_session_start_and_first_answer`,
`scrolling_starts_only_after_a_confirmed_not_text_answer`, and others listed in section 6.

*Behavior change the user will notice.* For a few tens of milliseconds after
entering scroll mode the indicator reads "em pausa" and the first key press may
pass to the application instead of scrolling. This is the intended trade-off.

### F-02 — Focus detection failed open (Medium, Confirmed, Fixed)

* `uia::focus_is_text_input` returned `false` when `GetFocusedElement` or
  `CurrentControlType` returned an error. `false` meant "not typing".
* `scroll_probe` returned immediately when no UI Automation object existed, so
  with the protection on, the protection never ran.
* If a probe thread hung or died, `probe_inflight` stayed `true` forever and no
  further probe was launched; the last state stayed in force indefinitely.

*Fix.* `uia::focus_kind` returns `Text`, `NotText` or `Unknown`; every error is
`Unknown`. The guard treats a probe running longer than 1.5 s, or a "not text"
answer older than 3 s, as "unknown". A probe silent for 5 s is abandoned and
replaced (a late answer from an abandoned probe is ignored through a sequence
number). Editable combo boxes and writable documents now also count as text
fields (previously only `Edit` controls and writable `Document` controls).

*Consequence to be aware of.* If an application never gives UI Automation a
focused element, scroll mode will pass keys through there while the protection
is on. The indicator says *campo de texto não identificado*, and the user can
turn off *Pausar ao digitar* in Rolagem to scroll there. This is deliberate:
the request was to favor typing under uncertainty.

### F-03 — Residual gap after clicking into a field (Low, Confirmed, Open)

The focus is polled every 500 ms (`PROBE_EVERY`). After the user clicks into a
text field, a mode key typed before the next probe answers is still consumed
(up to ~0.5 s plus the probe's own latency). A synchronous check inside the hook
is impossible (UI Automation must not run in a low-level hook callback), and a
focus-change event subscription was judged too large a change to make without
Windows testing. Not changed. Manual test in `testing-windows.md` S.

*2.0.7 update (not verified on Windows).* Clicks, delivered keys and focus events now void
the known focus at once, and answers to older questions are discarded. For single-key
shortcuts the key then passes through until a new answer, asked at least 120 ms later.
Remaining: an application that moves focus more than 120 ms after the input, without any
focus event, or reports a wrong element.

### F-04 — Timeouts: hint mode versus scroll mode (Medium as documentation, Confirmed)

| | Hint mode | Scroll mode |
|---|---|---|
| Idle timeout 20 s | **Yes** (`on_tick`, `Phase::Hinting`) | **No** |
| Hard cap 90 s | **Yes** | **No** |
| Scan timeout | ~10 s while scanning, no hook yet | not applicable |
| Ends on Esc / its shortcut | Yes | Yes |
| Ends on window switch | Yes | Yes if *exit_on_focus_change* (default **on**) |
| Ends when Caxi is disabled (master switch) | Yes | Yes |
| Ends when a profile disables Caxi for the window | **Now yes**, but only if no site profiles exist (the site is not known to a hint session) (F-05) | **Now yes** (F-05) |
| Ends when a shortcut is being captured | **Now yes** (F-05) | **Now yes** (F-05) |
| Keys swallowed | hint letters, Backspace, Esc | only the keys bound to scroll actions |
| Watchdog (engine stalled > 3 s) | **Now yes** (F-08) | **Now yes** (F-08) |

The previous audit and the README described one 20 s / 90 s limit for "hint mode
or scroll mode". That was wrong for scroll mode. A time limit on scroll mode
would break its purpose (holding a key to scroll continuously for as long as
the user wants), so none was added. The mitigations for scroll mode are that it
only swallows bound keys, never with Ctrl/Alt/Shift/Win held, passes keys
through whenever typing is possible, and now has the watchdog.

### F-05 — Configuration changes during a running mode (Low–Medium, Confirmed, Fixed)

* `apply_config` and `apply_scroll_site` updated the `Scroller` settings but not
  the virtual keys registered in the hook (`SCROLL_VK`, written only at
  install). A remapped key kept the old binding until the mode was restarted.
* Turning *Pausar ao digitar* off while paused stopped polling, so the pause
  stayed in force with no way to clear it.
* A profile that disables Caxi for the foreground window released the hotkeys
  but left a running hint or scroll mode active.
* `Command::SuspendHotkeys` (shortcut capture in the settings window) left a
  running mode active, so a swallowing hook could coexist with key capture.

*Fix.* `update_scroll_bindings` (keeps pending key releases), `retune_scroll`
(updates speeds, keys and guard together), session-ending checks in
`apply_config` and `SuspendHotkeys`. The scroll session now remembers its site
so that re-resolution uses the same profile.

*Not covered by tests.* This engine code is Windows-only. It compiles and
lints for the Windows target but has not been run; see `testing-windows.md` S.

### F-06 — `Win+T` is an injected key combination (Low, Confirmed, docs fixed)

`taskbar.rs` sends four `SendInput` keyboard events (Win down, T down, T up,
Win up) to reveal an auto-hidden taskbar, only when auto-hide is on and the
taskbar is hidden, during scans started by the user. It is fixed, not
arbitrary, but it *is* a synthesized keystroke and another program that listens
for Win+T would see it. The previous audit said "no … keystrokes are injected".
Behavior unchanged; documentation corrected. Caxi does not synthesize any other
keyboard input: the other `SendInput` uses are mouse clicks and mouse-wheel
events.

### F-07 — Defensive gaps in the hook (Low, Potential, Fixed)

* Mode exclusion holds by reading: `on_hint_hotkey` ends scroll mode first,
  `on_scroll_toggle` ends the hint session first and refuses while scanning.
  So two hooks are **not** reachable today. If it ever became reachable,
  `OWNER_THREAD` would be zeroed by the first `Drop`, while the second hook
  would still swallow keys. Now `install_*` fails if a hook already exists, and
  `hook_proc` never swallows when there is no owner thread.
* A "swallowed" flag could remain set after a pass-through press, which would
  later swallow the matching key release. Now cleared whenever a bound key is
  passed through.

### F-08 — Stalled engine thread (Low, Potential, Fixed)

The hook callback only posts messages. If the engine thread blocked or died
without unwinding, swallowed keys would go nowhere and the mode could never be
cancelled. Panics inside the thread are safe (the engine value is dropped during
unwinding, which removes the hook; the profile does not use `panic = "abort"`),
but a block is not. The engine thread now calls `heartbeat()` on every 250 ms
tick and on every hook message; the hook passes every key through if more than
3 s pass without one. Process exit always removes the hook (Windows).

### F-09 to F-12 (Open or informational)

* **F-09** Both reads are of files in the user's own profile or chosen by the
  user in a dialog. Not changed to avoid new failure modes; a size limit
  (for example 1 MiB with a clear message) is a reasonable next step.
* **F-10** Profiles are trusted input. A shared profile file could disable
  *Pausar ao digitar* for an app. Applying it needs an explicit click. Treat
  profiles from others like any configuration file.
* **F-11** Someone who can write `%APPDATA%\Caxi\config.toml` can already do more
  harm than this, and the `Run` entry only ever points at the running Caxi.
* **F-12** No effect; left alone to keep this change set small.

## 4. What was checked and found sound (re-verified in this review)

| Area | Result | How |
|---|---|---|
| Network | No network code, URL or socket use in the Caxi crates | `grep` over all `.rs` and manifests |
| Network crates in the **Windows** dependency graph | None (`tokio`, `mio`, `socket2`, `hyper`, `reqwest`, `rustls`, `openssl`…) | `cargo tree --target x86_64-pc-windows-msvc -e normal` |
| Keystroke content | The hook callback never stores key values: it posts virtual-key codes only for hint letters / Backspace / Esc, or an action code in scroll mode | Read `keyhook.rs` |
| `GetAsyncKeyState` | Used only to read modifier state, the Shift key for a context menu, and whether the hotkey is still held | `grep` |
| Clipboard, screen capture, raw input | No clipboard or screen-capture API in Caxi code. `winit` registers raw input without `RIDEV_INPUTSINK` by default (`DeviceEvents::WhenFocused`); `eframe`/`egui-winit` do not change it | Source of `winit 0.30.x` in the cargo registry (not an executable inspection) |
| Logging | Log lines carry no element names, titles, URLs or keys | Read every `log::` call |
| Password fields | Password boxes are `Edit` controls, so they count as text fields and pause scroll mode. Caxi reads no field values. The only `Value` it reads is the browser address bar to find the site's host | `uia.rs` |
| Autostart | Opt-in (`start_with_windows` default `false`); `HKCU\…\Run` only | `autostart.rs`, `config.rs` |
| Privileges | Manifest requests `asInvoker`; no elevation code | `assets/caxi.manifest` |
| External processes | One: `%SystemRoot%\explorer.exe` by absolute path | `grep` |
| Config writes | Written to a temporary file and renamed; a corrupt file is kept as `.bad` | `config.rs` |
| `unsafe` | Confined to `platform-windows` (FFI to Win32/UIA/GDI). Not individually audited line by line | Reading and `grep` |
| Dependencies | `cargo audit`: **0 vulnerabilities, 0 warnings**, 283 crates, 1667 advisories (database fetched 2026-12-21) | `cargo audit` |

**Not re-verified, taken from the previous audit only:** the import table of the
built executable, and that the release build imports no networking DLL. No
executable was provided to me, and I did not build one.

## 5. The antivirus detection (H-01)

I have no evidence either way about whether `Trojan:Win32/Wacatac.B!ml` or
`.H!ml` are false positives, and this audit does not claim they are. What the
code does contain is the combination that machine-learning engines are known to
weigh heavily: a low-level keyboard hook, `SendInput`, `RegisterHotKey`, a
registry `Run` value (opt-in), a hidden GUI subsystem, and an unsigned binary
with no reputation. The executable under review was also built with **MinGW**
(`-UNOFFICIAL-mingw-build`), a toolchain the project does not release with. A
different toolchain produces different code and metadata and may be classified
differently, in either direction. Neither the old nor the new variant is
proof.

What follows from that, within the constraints given (no obfuscation, packers,
evasion or behavior changes made to alter a classification):

1. Build with the project's real toolchain (Rust MSVC) locally: `docs/windows-local-build.md`.
2. Check the result with your own Microsoft Defender, without exclusions or
   disabling protection.
3. If it is still flagged, prepare a false-positive review with
   `docs/microsoft-submission.md`. Nothing has been submitted.
4. Code signing and reproducible, attested builds (`docs/code-signing.md`,
   `release.yml`) remain the lasting remedy.

## 6. Test results

See `test-results.md` for the full commands and outputs. In short:

| Check | Result | Where it ran |
|---|---|---|
| `cargo fmt --all -- --check` | pass | Linux, rustfmt 1.11.0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass | Linux (does **not** lint `cfg(windows)` code) |
| `cargo clippy … --target x86_64-pc-windows-msvc -- -D warnings` | pass | Linux cross-**check** only; nothing linked or executed |
| `cargo test --workspace --locked` | **165 passed**, 0 failed (baseline: 152) | Linux |
| `cargo audit` | 0 vulnerabilities, 0 warnings | Linux |
| Windows runtime behavior | **Not tested** | — |

New tests (13, all in `caxi-core/src/typing.rs`): start paused when protection
is on; never pauses when off; scroll starts only after a confirmed answer; a
text field pauses and leaving resumes; a failed probe means pass-through; an old
answer is not trusted; a hung probe stops being trusted; enabling mid-session
starts from unknown; disabling mid-session clears a pause; time going backwards
does not panic; the swallow decision requires certainty; keys pass between
session start and the first answer; watchdog boundary.

The engine and hook wiring that *uses* these functions is Windows-only and is
verified to compile and lint, not to behave.

## 7. Risks that remain

1. **Not run on Windows.** The F-01/F-02/F-05/F-07/F-08 fixes in `engine.rs`,
   `keyhook.rs` and `uia.rs` have never executed. Run `testing-windows.md` S.
2. **F-03:** up to ~0.5 s (+ probe latency) after clicking into a field in which
   a mode key can still be consumed.
3. **Apps without UI Automation focus information** make scroll mode pass keys
   through while the protection is on (by design).
4. **Text-field recognition is limited to `Edit`, editable `ComboBox` and
   writable `Document`.** Custom controls and terminals that do not expose
   these types are treated as non-text and rely on the 0.5 s polling.
5. **Watchdog false trigger:** if the engine thread were legitimately busy for
   more than 3 s, keys pass through during that time (safe direction).
6. **Antivirus classification** is outside Caxi's control; see section 5.
7. **F-09, F-10, F-11** (open, low).
8. **Hint mode consumes hint letters by design** for up to 20 s/90 s.
9. **`Win+T` injection** can trigger other software that listens for that combination.
10. **Toolchain differences:** Linux checks used Rust 1.97.1 (Ubuntu) and 1.100.1
    (conda-forge); CI uses `stable`. The project's own MSRV is 1.95 and was not
    tested separately.
11. **Executable not inspected:** no binary was analyzed, so import-table and
    packing claims are unverified by me.

## 8. Third pass: release candidate review (2026-12-21)

Found by reading the code; none was reproduced on Windows.

| ID | Severity | Finding | Status |
|---|---|---|---|
| R-01 | Medium | The hook decided again on every auto-repeat. A press delivered while paused could have its release swallowed (stuck key); a swallowed press followed by a modifier lost its release (endless scroll); a key held at install could be taken over | Fixed (`KeyPress`) |
| R-02 | Medium | A writable `Document` without `ValuePattern` counted as "not text" | Fixed (`TextPattern` read-only attribute) |
| R-03 | Low | Pausing did not restore the pointer moved for wheel input; repeats could restart scrolling while paused | Fixed |
| R-04 | Low | With "exit on window switch" off, scroll mode kept running in an application where Caxi is disabled | Fixed |
| R-05 | Low | TOML errors in `caxi.log` quoted lines of the configuration | Fixed |

Open limitations (in addition to section 7): a mode that ends while its key is
still held (Esc, or the last hint letter) lets later auto-repeats reach the
application; keyboard messages to the engine can be lost while the tray menu is
open (press and release the scroll key again, or Esc); with very long FilterKeys
repeat delays (over 1.5 s) a repeat is treated as a new press; terminals are not
recognised as text fields.
