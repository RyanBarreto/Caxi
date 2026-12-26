# Architecture

## Flow

1. A global hotkey (`RegisterHotKey`) fires on the **engine thread**.
2. A worker thread scans the foreground window's UI Automation tree.
3. Interactive, visible, enabled elements become `core::Element`s
   (duplicates with identical rectangles are dropped).
4. `core::HintSet` assigns prefix-free labels (`A`, `S`, `DF`, ...).
5. The engine shows a transparent overlay and installs a keyboard hook.
6. Typed keys narrow the labels; when one is complete, the overlay and hook
   are removed and a worker thread activates the element.

## Crates

| Crate | Responsibility |
|---|---|
| `caxi-core` | `Element`, `Rect`, `Role`; label generation and matching (`HintSet`); `Hotkey`/`Key` parsing and validation; `Appearance` + `Rgb`; `raster` (software label rasteriser); `scroll` (settings, key bindings and the `Scroller` state machine); `settings` (`Settings` + sparse `Overrides`); `profile` (matching, priority/inheritance, import/export); `Config` v2 load/save/repair/migration. No OS code. |
| `caxi-windows` | Engine thread (`engine`), UI Automation (`uia`), layered overlay (`overlay`, `gdi`), keyboard hooks (`keyhook`), foreground watcher, taskbar discovery (`taskbar`), scroll delivery + indicator (`scrollmode`), process identification (`process`), native file dialogs, tray, autostart, single-instance guard. `keymap` and `autostart::run_command` are pure and tested everywhere. |
| `caxi` | The app: egui settings window (`app`, `ui/*`), `ConfigStore`, draft validation (`validate`), file logger, icon blobs (`branding`), hotkey capture, UI texts (pt-BR). `build.rs` embeds `assets/caxi.ico`. |

## Threads

```
 GUI thread (eframe)                  engine thread (Win32 message loop)
 ───────────────────                  ──────────────────────────────────
 settings window     ── Command ──▶   RegisterHotKey / WM_HOTKEY
 reads config        ◀── Event ────   tray icon, overlay window, key hook
 request_repaint()   ◀── notify ───   state machine: Idle → Scanning → Hinting
                                          │ spawn                │ spawn
                                          ▼                      ▼
                                     scan worker           activation worker
                                     (UIA FindAll)         (Invoke, Toggle, ...)
```

* The GUI never touches Win32 hotkey/overlay state, and the engine never
  touches egui. They only exchange `Command`/`Event` values over channels; the
  engine wakes the GUI with `egui::Context::request_repaint`.
* Slow UI Automation calls run on worker threads, so an unresponsive target
  application cannot freeze the hotkey, the tray or the settings window.
  A scan that takes more than 10 s is abandoned.
* The engine initialises COM as a **multithreaded apartment** and keeps it
  alive, because UIA elements are handed to worker threads.
* The tray icon lives on the engine thread (it needs a message loop). It
  therefore keeps working while the settings window is hidden. When the
  window is hidden, eframe 0.38 still calls `App::logic` after
  `request_repaint`; that is how a tray click shows the window again.
* If the tray cannot be created, the window is shown and closing it only
  minimises, so the user can never lose the UI.
* A mutex (`Local\Caxi.SingleInstance`) prevents two instances from
  fighting over the hotkey; a second launch raises the first window.

## Focus: why a keyboard hook and not a focused overlay

Giving the overlay keyboard focus would make the target application lose
focus, which closes open menus and pop-ups and changes which control is
focused. Instead:

* The overlay is `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW |
  WS_EX_TOPMOST | WS_EX_LAYERED`: click-through, never activated, never reads input.
* While hints are shown, a `WH_KEYBOARD_LL` hook swallows letters, digits, Esc
  and Backspace and forwards them to the engine as thread messages.
* Safety rules: the hook callback only posts a message (no work, no blocking);
  modifier keys always pass through; any other key cancels hint mode and is
  delivered normally (Alt+Tab, Enter, arrows keep working); the hook is
  installed only after the scan finished (a blocked engine thread must never
  stall system-wide typing) and removed on `Drop`; hint mode ends
  automatically if the foreground window changes, after 20 s without input, or
  after 90 s in total. Auto-repeat of the hotkey's own key is ignored.

## Activation

Order used by `uia::activate` (the method that succeeded is reported in the UI):

| # | Method | Kind |
|---|---|---|
| 1 | `SetFocus` for text inputs | focus only |
| 2 | `Invoke` | accessibility pattern, the app performs the action |
| 3 | `Toggle` | accessibility pattern |
| 4 | `SelectionItem.Select` | accessibility pattern |
| 5 | `ExpandCollapse` | accessibility pattern |
| 6 | `LegacyIAccessible.DoDefaultAction` | accessibility pattern (older apps) |
| 7 | Synthetic mouse click (`SendInput`), **only if enabled** in Advanced settings | real input |
| 8 | `SetFocus` if focusable | focus only |
| – | otherwise an error is shown | – |

A synthetic click moves the pointer to the element's centre, clicks, and puts
the pointer back. It cannot reach elevated windows (UIPI) and clicks whatever
is on top at that point.

## Scanning

`FindAllBuildCache` with a UIA cache request (one cross-process round trip for
all properties), using the control view. An element is kept when it is
visible, enabled, has a non-empty rectangle whose centre lies inside the
window, and either has an interactive control type (button, link, menu item,
tab, check box, radio button, combo box, edit, list/tree/data item) or exposes
Invoke / Toggle / SelectionItem / ExpandCollapse. At most 300 elements.

## DPI

The process is per-monitor-DPI-aware (set by winit before any window exists),
so UI Automation rectangles, window coordinates and `SendInput` all use
physical pixels. The overlay spans the virtual desktop; each label's font size
is scaled by the DPI of the monitor it sits on (`GetDpiForMonitor`).

## Hotkey registration

`RegisterHotKey` always with `MOD_NOREPEAT`. A new shortcut is registered under
a fresh id *before* the old one is released, so a failure (for example
`ERROR_HOTKEY_ALREADY_REGISTERED`) leaves the previous shortcut working and is
reported to the GUI. While the GUI captures a new shortcut, the current one is
suspended, so pressing it is captured rather than triggering hints.
`Hotkey::validate` rejects unsafe combinations (no modifier, Shift only,
combinations reserved by Windows).

## Configuration

`%APPDATA%\Caxi\config.toml`, written atomically (temp file + rename).
On load, each invalid field is reset to its default with a warning and a broken
file is preserved as `config.toml.bad`. The GUI and the engine's callbacks
save through one mutex-guarded `ConfigStore`.

## Autostart

`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Caxi` =
`"<path>\caxi.exe" --background`. If the user disables it from Task
Manager's Startup tab, Windows records that separately and this app's
checkbox does not reflect it.

## Appearance and real transparency

The overlay is one layered window covering the bounding box of the labels.
It owns a 32-bit premultiplied BGRA DIB; `core::raster` draws each label
(anti-aliased rounded box, border ring) with the user's colours and opacities,
and text is rendered by GDI as a grayscale coverage mask that is tinted and
composited with the *text* opacity. `UpdateLayeredWindow(ULW_ALPHA)` hands the
bitmap to DWM, so every pixel keeps its own alpha and the content underneath
shows through. Background, text and border opacities are independent. Typed
characters are drawn at 35 % of the text opacity.

## Profiles

`Config.global` is a full `Settings`; each `Profile` holds an `Overrides`
(every field an `Option`, generated by a macro so the two cannot drift).
`profile::resolve` layers `global <- app profile <- site profile`; within a
kind the most specific active profile wins (more label/path specificity).

* **App identification:** `process::info` (executable name from
  `QueryFullProcessImageNameW`, window class and title). Done on every
  foreground change through a WinEvent hook, which also re-registers the
  shortcuts of that profile (or unregisters them if Caxi is off there).
* **Site identification:** only for browsers, only while Caxi is on and a site
  profile is enabled. The address bar is read through UI Automation
  (`OmniboxViewViews` / `urlbar-input`), never the window title, and normalised
  by `SiteInfo::from_address`. A field that is focused, hidden or missing means
  "unknown", and the application profile applies.
* **When it is read** (`core::context::SiteTracker`, pure and unit-tested): at
  once on a window switch; 150 ms after the browser window's title changes (at
  most 600 ms apart); and every 1 s as a fallback. A window switch forgets the
  site immediately and late answers are discarded. A read without an answer for
  3 s drops the site. Reads happen on one worker thread (`sitewatch`), which
  caches the address element.
* **Application picker:** `windows::apps` collects, `core::apps` merges,
  searches and sorts. Loaded on demand; icons are loaded for visible rows and
  kept in a cache of at most 256.
* Global shortcuts cannot depend on the site (the OS registers them once), so
  site profiles inherit the browser's shortcuts; everything else is per site.
* A browser extension was evaluated and not built: it needs a native-messaging
  host (a second executable/service), against the "no extra services" goal.

## Taskbar

`taskbar` finds `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` (one per monitor) and
the hidden-icon flyouts (`NotifyIconOverflowWindow`,
`TopLevelWindowForOverflowXamlIsland`) by class; Search, quick settings,
calendar and notification centre are windows of shell hosts and are scanned when
in front (`is_shell_window`). The Start menu is deliberately not one of them: the
taskbar's Start button is labelled and can be activated, but once the menu is open
Caxi neither scans it, follows it nor scrolls it (`core::shell::is_start_menu_exe`),
so the native keyboard navigation of Windows is left alone. No coordinates are hard-coded: rectangles come from
UI Automation in physical pixels, so DPI and monitor layout do not matter. With
auto-hide on and the bar hidden, a worker waits for the shortcut's modifiers to
be released, sends `Win+T`, waits for the bar to slide in and gives the focus
back if hints are cancelled. After a taskbar item is activated, a ~350 ms
follow-up scan labels the flyout it opened (not the Start menu: it ends as soon as
the Start menu has the focus).

## Scroll mode

* `core::scroll::Scroller` integrates held keys into wheel units
  (120 = one notch) per 16 ms tick: sensitivity x speed multiplier, optional
  progressive acceleration capped by the max speed, optional smoothing of the
  ramp-up. Releasing a key stops that axis at once. Fully unit-tested.
* A low-level hook exists **only while the mode is on**; it swallows only the
  bound keys, ignores everything when Ctrl/Alt/Shift/Win is held, and is
  bypassed while a text field has the focus (UI Automation probe every ~0.5 s).
* Target area: nearest scrollable ancestor (`ScrollPattern`) of the focused
  element, else the window's client area; `N` cycles through all scrollable
  areas (full tree search, only on demand). Re-aimed after 2 s of inactivity.
* Delivery: `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL` posted to the window under the
  area (pointer untouched; default), real wheel input (pointer moved and
  restored), or `ScrollPattern.Scroll` on a worker.
* The 16 ms timer only runs while a direction key is held; idle cost is zero.

## Performance and cleanup

No polling when idle: the engine blocks in `GetMessage`; the 250 ms timer runs
only during scans, hints, scroll mode, previews and follow-ups. UI Automation
work never runs on the engine or GUI thread. Hooks, overlays, hotkeys, the
foreground watcher and the tray icon are RAII values released on `Drop` and in
`Engine::cleanup`; a 3 s watchdog exits the process if the GUI does not close
after "Sair" in the tray.

## Future platforms

A Linux/X11 backend would be a sibling crate offering the same `Command`/`Event`
surface (AT-SPI2 for discovery and actions, `XGrabKey` for the hotkey, an
override-redirect window for the overlay). Wayland is substantially harder (no
global key grabs, restricted overlays and input injection).

## Internationalization (2.0.6)

`caxi-core::i18n` holds the embedded TOML catalogs (TOML because `toml` is already a dependency), the language list and `Message` (key plus parameters, rendered when shown). The current language is one atomic value read by the GUI and engine threads. Only detection is Windows-specific (`caxi-windows::locale`). A missing key falls back to English, then to the key. Logs stay in English.

## Single-key shortcuts (2.0.7, extended in 2.0.8)

- `caxi-core/src/single.rs`: pure state machine (presses, modifier taps, focus gate).
- `platform-windows/src/singlekey.rs`: a hook thread (keyboard, mouse, WinEvent, timers)
  and a UI Automation worker. The hooks only read state and post messages.
- The engine handles `WM_APP_SINGLE` like `WM_HOTKEY`.

Priority: capture in settings (everything suspended) > hint mode / scroll mode keys >
single-key and registered shortcuts > the application. In hint mode a single-key shortcut
that is not a letter or digit closes the mode. Letters and digits are label input.

A key is consumed only if: the latest answer says "not text", is at most 1.5 s old, was not
voided by later input, refers to the same foreground and focused windows, there is no
system caret, and no other key or button is down.

## Keys, layouts and capture (2.0.8)

`core::hotkey` identifies a key by virtual-key code; configuration names (`Oem1`, `NumAdd`)
never contain `+`. Labels come from `platform::layout` (`MapVirtualKeyExW`), and typed
symbols from `VkKeyScanExW`; `ToUnicode` is never called, so dead-key state is untouched.
`platform::capture` is the pure capture state machine; `capturehook` feeds it.

