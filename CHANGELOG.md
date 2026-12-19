# Changelog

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
