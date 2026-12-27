# Changelog

## [2.0.9] - Configurable right mouse button

Pre-alpha. Not yet tested on real Windows.

### Added
- "Right mouse button" shortcut: one key (default Shift), per profile, can be disabled.
- Real press and hold: the button goes down when the label is completed and up when
  the key is released. Also released on Esc, disable, profile or settings change,
  closed target, desktop switch, exit, and after 60 seconds.

### Changed
- A held Ctrl, Alt or Shift is released for the application before the right button goes
  down, so it receives a plain right click. Up to 2.0.8, Shift reached it too (Explorer
  showed the extended menu).
- A letter or digit used as the right button is left out of the labels.
- With swapped mouse buttons, the keyboard right click now sends the logical right button.

### Compatibility
- 2.0.8 settings load unchanged and use Shift. 2.0.8 ignores the new option and drops it
  when it saves.

## [2.0.8] - Single-key shortcut fixes and extended keyboard support

Pre-alpha. Not yet tested on real Windows.

### Fixed
- Ctrl, Alt and Shift alone could not be captured: the settings window counted the
  modifier's own key event as "another key".
- Single keys never acted on Chrome, Edge and other Chromium pages: every web document
  offers UI Automation `TextEdit`, which was taken as a text field even when read-only.
- Caps Lock and the numeric keypad could not be captured; Delete and others were refused.

### Added
- Punctuation, accent (dead) keys, numeric keypad, Caps/Num/Scroll Lock, Pause, Backspace,
  left/right modifiers, `Shift+symbol` and `AltGr+key`, labelled by the active layout.
- "Typing protection" setting (Smart, Always active, Off), per profile.
- Native shortcut capture with Confirm, Clear and Cancel.

### Changed
- Modifier tap limit: 700 ms to 1000 ms.
- Space, Enter, Tab, Esc, Delete, Backspace and arrows are accepted alone, with a caution.

### Compatibility
- 2.0.7 settings load unchanged. Going back to 2.0.7 after using a new key or a new
  setting makes that version restore its default shortcut.

## [2.0.7] - Single-key shortcuts and smart typing protection

Pre-alpha. Not yet tested on real Windows.

### Added
- The three global shortcuts accept a single key: A-Z, 0-9, F1-F24, Insert, Home,
  End, Page Up, Page Down, or Ctrl, Alt, Shift tapped alone.
- Automatic typing protection for single keys (all but F1-F11 and F13-F24): they
  act only when the focused element is positively not a text field.
- Terminals, code editors, spreadsheets, chat programs, Start/Search and Caxi's own
  window are always treated as typing.

### Changed
- While a single key is configured, Caxi keeps low-level keyboard and mouse hooks
  installed and checks the focused element about every 500 ms. See SECURITY.md.
- Scroll mode (with typing protection) now also reacts to clicks and focus changes,
  which narrows audit finding F-03. It uses the same hooks while the mode is on.

### Compatibility
- 2.0.6 settings load unchanged; default shortcuts are unchanged.
- Going back to 2.0.6 after choosing a single key makes it restore that default.

## [2.0.6] - Internationalization and language support

Pre-alpha. Not yet tested on real Windows.

### Added
- Interface in Português (Brasil), English (United States) and Español: window, tray, file dialog titles and filters, scroll indicator, warnings and errors.
- Automatic detection of the Windows display language; manual choice under *General → Language*, applied without restarting.
- `language` setting (`auto`, `pt-BR`, `en-US`, `es`). 2.0.5 files load unchanged.
- `docs/TRANSLATING.md` and checks that keep catalogs and code in step.

### Changed
- Long row labels in the settings window wrap instead of being cut with "…".
- The scroll indicator widens to fit longer text.
- Messages that stay on screen follow a change of language.
- The decimal separator of the scroll indicator follows the language.

## [2.0.5] - Dynamic profiles and application picker

Pre-alpha. Not yet tested on real Windows.

### Added
- Website profiles now follow tab switches and navigation in the same window.
- "+ Adicionar perfil" with separate application and website flows.
- Application picker (running and installed programs, icons, search, filters,
  "Procurar…").
- Website matching with optional subdomains; "Usar site atual".
- Profile search, per-row enable switch, in-use and conflict indicators.
- "Perfil ativo" in the settings window and the tray.

### Fixed
- A website profile's colours, speeds or on/off state could stay applied, or not
  apply at all, after changing tab or URL.
- A full address pasted as a site (`https://www.youtube.com/`) never matched.
- The path `/r/rust` also matched `/r/rustlang`.
- A missing-glyph box appeared in place of the status dot.

### Changed
- A website profile with a path now always beats a domain-only one.
- Path profiles match whole segments only. A 2.0.4 rule relying on a partial
  segment (`/r/ru`) must be edited.
- Exported profiles no longer include local program paths.
- Duplicated profiles start disabled.

## [2.0.4] - Security, trust and distribution

Transparency and hardening release. No feature was removed or changed and the
interface is the same. Antivirus and SmartScreen outcomes have **not** been
tested and are not claimed to have changed (see "Not done / needs outside
action" below).

### Security
- `caxi.log` no longer records the name of the UI element that was activated
  (it could be a file name, a message subject or a document title); only the
  activation method is logged.
- The "open folder" button starts `%SystemRoot%\explorer.exe` by absolute path
  instead of searching for `explorer`.
- Security audit of the code and its dependencies: see
  [docs/security-audit.md](docs/security-audit.md). `cargo audit` reports no
  vulnerabilities or warnings.

### Release candidate review (third pass)
- A key press now belongs either to the application or to Caxi from the first
  key-down until release. Before, a change of pause or a modifier in the middle
  of a press could leave a key stuck in the application or keep scrolling.
- A key already held when a mode starts stays with the application.
- Entering a text field while scrolling also restores the mouse pointer.
- With "exit on window switch" off, scroll mode now ends in an application where
  Caxi is disabled.
- Documents that expose only a UI Automation `TextPattern` are now checked for
  being writable.
- `caxi.log` no longer quotes lines of an invalid `config.toml`.
- Added `scripts/build-local.ps1`; the previous host check was always true.
- Workflows: explicit MSVC target, format and lint before a release, source zip
  without CRLF conversion, Node 24 versions of the GitHub Actions.

### Typing protection and hook safety (second audit)
- Scroll mode now starts with its keys **passing through**; they are consumed only
  after a probe positively confirms that no text field has the focus. Before,
  the first keys could be swallowed while the focus was still being identified.
- A failed, missing or hung UI Automation probe now means "unknown" and keys pass
  through (before it counted as "not typing"). Editable combo boxes and writable
  documents are recognised as text fields. The indicator says why scrolling is
  paused (*digitando* or *campo de texto não identificado*).
- The keyboard hook never swallows keys when no thread would receive them, when
  the engine thread stopped responding (watchdog, 3 s) or when another hook
  already exists; a second hook can no longer be installed.
- Changing settings or the site profile while scroll mode runs now also updates
  the keys the hook listens to and recomputes the text-field pause. Disabling
  Caxi for the current window, or starting to capture a shortcut, ends running modes.
- Documentation corrected: the 20 s / 90 s limits are hint-mode only; Win+T is
  an injected key combination. See [docs/security-audit-v2.md](docs/security-audit-v2.md).

### Executable
- The executable now embeds a Windows manifest that requests normal user
  privileges (`asInvoker`, no UI access) and declares Windows 10/11 support.
  Previous builds had no manifest.
- Version information is complete and in English: Product Name "Caxi", File
  Description "Keyboard Navigation Tool for Windows", File and Product Version
  2.0.4, Original Filename `caxi.exe`, copyright consistent with `LICENSE`.
  The icon is unchanged.
- Release profile: one codegen unit. MSVC builds link the C runtime
  statically so no Visual C++ Redistributable is needed.

### Build and distribution
- New `release.yml`: official builds from a version tag on GitHub-hosted
  Windows runners, `SHA256SUMS.txt`, a GitHub build-provenance attestation
  (`gh attestation verify`), and a draft release.
- CI: `--locked` builds, least-privilege permissions, a dependency audit (also
  weekly), SHA-256 in the build summary. Dependabot for Cargo and Actions.

### Documentation
- README: new "Security and privacy" section (why the APIs are used, how
  keyboard events are handled, verifying the SHA-256, antivirus detection vs.
  SmartScreen reputation). Updated Portuguese README.
- New `SECURITY.md`, `docs/security-audit.md`, `docs/code-signing.md`
  (free signing options) and `docs/msix-feasibility.md` (Microsoft Store).

### Not done / needs outside action
- The executable is **not** digitally signed. A free route (SignPath
  Foundation) requires an application and approval.
- SmartScreen reputation cannot be set by code; it builds over time.
- Antivirus false positives must be reviewed by each vendor.
- A Microsoft Store/MSIX package is assessed only; it is not part of this release.

## [2.0.3] - Start menu left to Windows, clearer download and docs

After manual testing on a real Windows machine, the Start menu turned out to
be fully usable by keyboard with Windows' own navigation, so Caxi no longer
tries to integrate with it. This release removes that code, keeps everything
else, and reorganises the documentation around downloading the ready-made
`.exe` from GitHub Releases. This version has been built and unit-tested, but
it has **not** been checked by hand on Windows yet.

### Removed
- Dedicated Windows Start menu integration: labels over the Start menu, its
  detection (the Start host is no longer a "surface"), automatic discovery of
  its elements after it opens, and the Start-vs-Search arbitration.
- Obsolete Start menu detection and diagnostic mechanisms: the diagnostic mode
  (Settings > Diagnóstico, `--diagnostico`, `CAXI_DIAG=1`, the
  `caxi-diagnostico.on` marker file, `caxi-diagnostico.log`, `docs/diagnostico.md`)
  and the code that only fed it (element origin tracking, scan statistics, window
  band / z-order reports). The `diagnostics` key written by 2.0.2 is ignored
  when an existing `config.toml` is read.
- Start-specific scroll delivery; the Search host keeps its own.

### Changed
- Simplified Windows shell integration. The taskbar, its Start button and
  Search button, pinned and open apps, tray and hidden icons, clock,
  notifications and quick settings work as before; the Search flyout keeps its
  detection, retry, live refresh and scroll handling.
- Activating the taskbar's Start button ends the label session and the
  automatic follow-up: Caxi leaves the menu to the native keyboard navigation
  of Windows. While the Start menu has the focus, the label shortcut and scroll
  mode do nothing, and the taskbar shortcut still labels only the taskbar.
- Settings text for "Etiquetar automaticamente o menu aberto" and the taskbar
  hint no longer mention the Start menu.
- Improved README structure and accessibility (English and Brazilian
  Portuguese): download button, quick install, first steps, and a table of the
  files in a release; build instructions moved to a developer section.
- Updated Windows testing status: the project has been tried manually on a real
  Windows machine; it remains pre-alpha.
- Prioritized GitHub Releases as the recommended distribution method.
- Repository URL in `Cargo.toml` corrected (was a `YOUR_USER` placeholder) to
  `https://github.com/RyanBarreto/Caxi`.
- Version bumped to 2.0.3 (workspace, lockfile, executable metadata, UI).
- `docs/testing-windows.md`: Start menu checks replaced by section Q for 2.0.3.

### Preserved
Existing `config.toml` files (including those written by 2.0.2 and by Clickless)
load unchanged. Shortcuts, scroll mode, appearance, profiles, theme, icon and
the CI workflow are unchanged.

## [2.0.2] - Start menu and Search: structural fix, diagnostic mode

Windows 10 testing of 2.0.1 showed the Start menu and Search still got no usable
labels (only one stray label outside the menu). 2.0.2 reworks how the menu is
found and read. It was built and unit-tested without access to a graphical
Windows 10, so the behaviour on a real machine is **not yet verified**; the new
diagnostic mode exists to find the cause quickly if it still fails.

### Fixed
- **Which window is the menu.** The shortcut used to scan whatever
  `GetForegroundWindow()` returned and only looked at the Start windows when that
  window already belonged to the Start host. The open menu is now identified by
  what is on screen (visible, not cloaked, plausible size and class, z-order
  against the focus window) for every shortcut, so it is found even while the
  focus is on the taskbar, on nothing or on another process. Start and Search
  both being up keeps the one on top. `SearchUI.exe` (Windows 10 1903/1909) added.
- **Menu still loading.** The XAML tree of Start/Search is built on demand, and
  the main shortcut had no retry (only the taskbar follow-up did). A scan that
  finds too few elements is repeated (about 2.7 s at most), also for a menu the
  user opened by hand.
- **Alternative UI Automation roots.** If the window's own tree gives too little:
  the same tree limited to the monitor instead of the window rectangle, the raw
  view, the root reached from the element at the centre of the window, and
  child windows. The richest result is used.
- **Custom shell controls.** Focusable, named groups/panes/custom controls of
  Start/Search are accepted (they were dropped as "not interactive").
- **Live session lifetime.** A Start/Search session no longer ends because the
  focus moved to the taskbar, a pop-up or another shell window, nor when Start
  gives way to Search; it ends when no menu window is on screen or an ordinary
  window takes the focus.
- **Overlay above the menu.** The overlay is re-asserted as top-most while a
  menu is labelled.
- **Activation of Start items.** Folders expand, launching uses the item's
  default action before mere selection, an invokable ancestor or descendant is
  tried, and a real click is the last resort for visible shell items.
- Per-monitor DPI awareness is requested explicitly at start-up.

### Added
- **Diagnostic mode** (off by default, no rebuild): Settings > Diagnóstico,
  `--diagnostico`, `CAXI_DIAG=1`, or an empty `caxi-diagnostico.on` file in
  `%APPDATA%\Caxi`. Writes `caxi-diagnostico.log` with Windows build, candidate
  windows (process, class, hwnd, rectangle, cloaked, band), the chosen windows,
  per-strategy UI Automation counts and discard reasons, timings, one line per
  label with its origin (and whether it overlaps the menu), the z-order of the
  overlay against the menu, and the activation method. It never records typed
  text, search queries, window titles or element names. See `docs/diagnostico.md`.

### Preserved
Dark theme, no on-screen message while scrolling, labels, colours, transparency,
shortcuts, per-app and per-site settings, taskbar, scrolling and existing
configuration files are unchanged (`diagnostics` defaults to off in old files).

## [2.0.1] - Start menu, temporary scroll indicator, dark theme

### Added
- **Start menu support (Windows 10 and 11):** the labels now work with the Start
  menu already open, and keep working after it is opened from a taskbar label.
  All windows of the Start / Search hosts on screen are scanned together (list,
  tiles, folders, power menu, user, settings, documents, pictures, search box and
  results). The labels follow the menu: they are rebuilt when its content changes
  (folder expanded, power menu opened, results arriving) and removed when it
  closes. Nearly identical rectangles are merged, and partly visible elements
  are labelled where they can be seen. Activating a Start item that keeps the
  menu open (expand a folder, open the power menu) continues labelling without a
  shortcut. Scroll mode works in the Start menu.
- **Temporary scroll indicator:** it disappears 3 s after it last changed
  (speed, mode, area, pause) with a ~200 ms fade-out, while scroll mode stays
  active. Changing something shows it again and restarts the countdown; ordinary
  scrolling does not. Turning scroll mode off removes it at once. Driven by a
  single non-blocking OS timer.
- New scroll options (global and per profile): **Ocultar automaticamente o
  indicador de rolagem** (default on) and **Tempo de exibição** (1-10 s,
  default 3 s). Both are disabled when the indicator itself is off; with
  auto-hide off the indicator stays for the whole mode as before.
- **Interface theme:** *Seguir o sistema* (default), *Claro* and *Escuro*, on the
  Appearance page. Applied immediately, saved, and independent of the hint
  label colours and transparency. The title bar follows where Windows allows.

### Changed
- Taskbar follow-up looks for the opened flyout several times (350 ms up to
  about 3.7 s in total) instead of once, because Start can be slow to appear and
  to expose its content.
- The overlay is re-asserted above other top-most shell windows without
  activating anything, and an auto-hidden taskbar is no longer revealed while the
  Start menu is open.

### Fixed
- A follow-up with the focus still on the taskbar no longer gives up before the
  Start menu is on screen; cloaked (closed) Start windows are never mistaken for
  an open menu.
- Out-of-range indicator durations in old or hand-edited files are clamped
  instead of rejected; an unknown theme value falls back to *Seguir o sistema*
  without discarding the rest of the configuration.

### Compatibility
- Configuration files from earlier versions load unchanged; new fields take
  their defaults. Profiles inherit the new scroll options per option.

## [0.2.0] - Caxi

First release under the new name (formerly **Clickless**).

### Added
- **Caxi branding:** executable `caxi.exe`, window title, tray, config
  (`%APPDATA%\Caxi`), log, registry autostart value and documentation. The
  logo is embedded in the executable (ICO with 16/24/32/48/64/128/256 px), used
  by the window, taskbar, tray (grey variant when disabled) and the settings UI.
  Icon assets are reproducible with `tools/generate_icons.py`.
- **Migration from Clickless:** settings in `%APPDATA%\Clickless\config.toml`
  are imported on first run (file left untouched); the old autostart value is
  replaced so the app does not start twice; version-1 config files are upgraded in place.
- **Label appearance:** background / text / border colour and opacity
  (independent), font size and weight, padding, corner radius, border on/off,
  visual colour picker + HEX, live preview, "Testar na tela" on the real
  desktop, restore defaults. The overlay now uses per-pixel alpha
  (`UpdateLayeredWindow`) instead of a colour key, so transparency is real.
- **Profiles:** per application (executable, optional title/class) and per
  website (domain, optional path prefix) with site > app > global priority and
  per-option inheritance; override appearance, alphabet, size, shortcuts, scroll
  behaviour and on/off. Websites are identified from the browser address bar
  through UI Automation, never from the title alone. Create, edit, duplicate,
  delete, import and export; ready-made templates.
- **Taskbar:** labels for the taskbar of every monitor (and hidden-icon
  flyouts) together with the active window, plus an exclusive shortcut
  (`Ctrl+Alt+T`) that works with any application in front; auto-hide handled
  with `Win+T`; automatic follow-up labelling of the flyout a taskbar item opens.
- **Scroll mode:** `Ctrl+Alt+S`, `J K H L`, speeds `1`-`4` (0.5x/1x/2x/4x,
  editable), `N` next scroll area, `Esc` to leave. Continuous while held,
  immediate stop on release, smoothing, optional acceleration, max speed,
  sensitivity, vertical/horizontal, on-screen indicator, three delivery methods
  (wheel message, real wheel, UI Automation ScrollPattern). Pauses for text
  fields and for Ctrl/Alt/Shift/Win combinations.
- Shift while completing a label sends a right click.
- Settings window reorganised: Geral, Aparência, Atalhos, Rolagem, Perfis,
  Integração com Windows, Avançado, Sobre, with an apply/discard bar and validation.
- 63 new automated tests (99 in total).

### Changed
- Configuration format is version 2 (`[global]`, `[[profiles]]`); the engine
  receives the whole configuration through one `ApplyConfig` command.
- The engine follows the foreground window (WinEvent hook) so per-application
  shortcuts and "disabled here" profiles take effect without polling.
- Release profile optimised for size (`opt-level = "s"`, thin LTO, stripped).

### Fixed
- Hint mode treated the wrong key as "still held" when started from a
  shortcut other than the main one.

## [0.1.0] - Clickless (pre-rename)

### Added
- Graphical settings window (egui/eframe): status, enable/disable, shortcut capture,
  label alphabet, start with Windows, optional synthetic-click fallback.
- Settings persisted to `%APPDATA%\Caxi\config.toml` (atomic writes, per-field repair).
- System-tray icon with open / enable-disable / quit; closing the window keeps the app running.
- `--background` flag; "Start with Windows" via the per-user Run key.
- Single-instance guard.
- `Hotkey` model with parsing, canonical formatting and validation (core).
- Alphabet validation (core).
- File logger (`caxi.log`).
- CI job that builds `caxi.exe` and uploads it as an artifact.

### Changed
- Overlay no longer takes keyboard focus; keys are captured by a temporary
  low-level hook, so open menus and pop-ups in the target app stay open.
- UI Automation scan and element activation moved to worker threads; scan uses
  a cache request.
- Elements with identical rectangles are de-duplicated; per-monitor DPI font scaling.
- Activation now tries Invoke, Toggle, SelectionItem, ExpandCollapse and
  LegacyIAccessible before focus; synthetic click is opt-in.
- Minimum Rust version is 1.95 (required by eframe 0.38).

### Fixed
- Overlay stole focus and cancelled itself on `WM_KILLFOCUS`.
- The hotkey in `config.toml` was ignored (hard-coded Ctrl+Alt+F).
