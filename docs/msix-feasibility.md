# Microsoft Store (MSIX) feasibility for Caxi

Status: **assessment only; no package was built or tested.** The portable
`.exe` stays the primary distribution and the Store is never required.

## Account and cost

Individual developer registration on the Microsoft Store is free, and
Microsoft re-signs Store MSIX packages with its own certificate, so no
purchased certificate is needed. (Company accounts were also reported free
from May 2026; confirm in Partner Center.) Store submissions of an MSIX do not
need a CA-trusted signature of your own.

## Compatibility of current features with a packaged (full-trust) app

Caxi would be a classic Win32 desktop app packaged with the `runFullTrust`
capability. That capability is *restricted*: Partner Center asks you to justify
it, and "Win32 app packaged as MSIX" is the usual accepted answer.

| Caxi feature | Expected in MSIX | Notes |
|---|---|---|
| UI Automation scanning | Expected to work | Standard COM client; no special capability. **Needs testing.** |
| `WH_KEYBOARD_LL` hook, `RegisterHotKey`, `SendInput` | Expected to work in full trust | Packaged full-trust processes are not sandboxed from these APIs, but this needs verification on a real machine, and Store certification review may ask about the keyboard hook. |
| Per-monitor DPI, overlay window, tray icon | Expected to work | Same Win32 code. |
| Single instance (named mutex) | Works | |
| **Start with Windows** (`HKCU\...\Run`) | **Will not work as is** | Registry writes by a packaged app are virtualized and removed with the app. Needs the MSIX `startupTask` extension and a code path that uses it when packaged. |
| Config/log in `%APPDATA%\Caxi` | Works but redirected | Writes are redirected to the package's private store; the "Open folder" button would show the wrong folder. Needs a package-aware path. |
| Import/export via native file dialogs | Works | |
| Importing existing Clickless/Caxi settings from `%APPDATA%` | Likely **not visible** from the package | Migration needs a decision. |
| Programs run as administrator | Same limitation as today | UIPI applies. |

## Verdict

Feasible, with real work: (1) an autostart path using `startupTask`,
(2) package-aware config/log locations, (3) a manifest with identity and the
`runFullTrust` capability, (4) a packaging step in CI, and (5) an on-device
test of the hook and UI Automation inside the package. Because the Store
listing needs a keyboard-hook justification and none of this could be tested
here, it is **proposed as a future release (not 2.0.4)**. When done, it must
be offered *in addition to* the portable `.exe`, with the app detecting
whether it is packaged (`GetCurrentPackageFullName`) so one code base serves
both.
