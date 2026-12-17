# Changelog

## [Unreleased]

### Added
- Graphical settings window (egui/eframe): status, enable/disable, shortcut capture,
  label alphabet, start with Windows, optional synthetic-click fallback.
- Settings persisted to `%APPDATA%\Clickless\config.toml` (atomic writes, per-field repair).
- System-tray icon with open / enable-disable / quit; closing the window keeps the app running.
- `--background` flag; "Start with Windows" via the per-user Run key.
- Single-instance guard.
- `Hotkey` model with parsing, canonical formatting and validation (core).
- Alphabet validation (core).
- File logger (`clickless.log`).
- CI job that builds `clickless.exe` and uploads it as an artifact.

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
