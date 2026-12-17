# Architecture

## Flow

1. Global hotkey fires.
2. The backend finds the foreground window and walks its accessibility tree.
3. Interactive, visible, enabled elements become `core::Element`s.
4. `core::HintSet` assigns prefix-free labels (`A`, `S`, `DF`, ...).
5. An overlay window draws the labels and reads keys.
6. When a label is fully typed, the backend activates that element.

Steps 3 and 4 are shared; 1, 2, 5 and 6 are per-platform.

## Crates

| Crate | Responsibility |
|---|---|
| `clickless-core` | `Element`, `Rect`, `Role`, label generation, `HintSet` matching, `Config` |
| `clickless-windows` | UIA client (`uia.rs`), overlay + key handling (`overlay.rs`) |
| `clickless` | Executable: hotkey, message loop, glue |

Future: `clickless-x11`, `clickless-wayland`.

## Platform notes

### Windows
- **Discovery:** UI Automation (`IUIAutomation::FindAll`). Should move to cache requests for speed.
- **Action:** Invoke -> Toggle -> SelectionItem -> SetFocus. A synthetic mouse click via `SendInput` is the planned fallback.
- **Overlay:** layered, topmost, click-through window using a colour key for transparency. It takes keyboard focus while active; losing focus cancels.
- **DPI:** process is per-monitor-v2 aware so UIA and window coordinates agree.
- **Limit:** UIPI blocks interaction with elevated windows.

### Linux / X11 (planned)
- AT-SPI2 over D-Bus (`atspi`/`zbus` crates) for discovery and actions.
- `XGrabKey` for the hotkey, an override-redirect window for the overlay, XTest for fallback clicks.
- Toolkits expose AT-SPI differently; Chromium/Electron need accessibility forced on.

### Linux / Wayland (planned, hardest)
- No global key grabs: use the GlobalShortcuts portal.
- Overlays need `wlr-layer-shell` (Sway, Hyprland, KDE) and are not available on GNOME/Mutter without an extension.
- Synthetic input requires the RemoteDesktop portal, libei, or uinput.

## Fallback mode (planned)
For apps with no usable accessibility tree, a recursive screen-grid mode (like `warpd`) lets the user narrow down to a point and click it.
