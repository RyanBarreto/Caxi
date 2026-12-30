# Security policy

## Reporting a vulnerability

Please report security problems **privately**, so users are not put at risk
before a fix exists.

1. Open the repository's **Security** tab and choose **Report a vulnerability**
   (GitHub private vulnerability reporting).
2. If that option is not available, open a normal issue titled
   "Security contact request" **without any technical detail**, and a
   maintainer will arrange a private channel.

Please include: the Caxi version (Properties > Details of `caxi.exe`), your
Windows version, what you observed, and steps to reproduce it. Do not post
exploit details, proofs of concept or personal data in public issues.

This is a volunteer project. The aim is to acknowledge a report within
7 days and to keep you informed until it is resolved; these are targets, not
guarantees. Reporters who want to be credited in the changelog will be.

## What is in scope

- Anything that lets Caxi read, store, log or transmit keystrokes or on-screen
  content beyond what it needs to place labels and activate an element.
- Privilege escalation, or running code with more rights than the user has.
- Unsafe handling of the configuration, profile import files or log file.
- A release file whose SHA-256 or build attestation does not match the
  published source.

Out of scope: Windows limitations documented in the README (for example,
programs run as administrator cannot be controlled), and antivirus or
SmartScreen *reputation* warnings (see below).

## Antivirus detections and SmartScreen warnings

If your antivirus flags a release file, or SmartScreen warns about it, that is
usually a *heuristic* or *reputation* result, not proof of malicious code. See
the "Security and privacy" section of the [README](README.md#security-and-privacy)
to verify your download. If you believe a file was tampered with, report it
privately as described above. If you are sure the file is the official one,
you can submit it as a false positive to the vendor (for Microsoft Defender:
the Microsoft Security Intelligence file submission page). Please do **not**
disable your antivirus or add exclusions on Caxi's account.

## Data Caxi keeps

- No typed keys or credentials are stored or sent. The keyboard hook keeps, in
  memory only, which physical keys are currently down and who owns each one.
- `%APPDATA%\Caxi\config.toml` holds your settings, including the application
  names and site addresses of the profiles you create.
- `%APPDATA%\Caxi\caxi.log` holds events and errors. It can contain file paths
  (and so your Windows user name). Review it before attaching it to an issue.

## Right mouse button (2.0.9)

While Caxi itself holds the right button down, and only then, a low-level mouse hook notices
whether the physical button was pressed or released, so that Caxi does not release it for the
user. It does not read or store pointer positions. Nothing about the keys used is logged.

## Single-key shortcuts (2.0.8)

Only when such a shortcut is configured (or during scroll mode with typing protection)
Caxi installs `WH_KEYBOARD_LL`, `WH_MOUSE_LL` and two out-of-context WinEvent hooks, on a
dedicated thread. In memory: which keys are down, whether a dead key is pending, and whether
the focused element accepts text or is sensitive. No key or text is logged; the debug log may
record only the focus classification. From UI Automation only the control type, pattern
read-only flags and the is-password flag are read.

**Shortcut capture** installs a second keyboard hook only while the settings window waits for
a shortcut (30 s at most). It acts only while a Caxi window is in front, lets modifiers, Win,
Alt+Tab and Alt+F4 through, and keeps just the one shortcut being formed.

**"Always active"** typing protection is an explicit user choice: the bound key is taken from
ordinary text fields. Password fields, terminals, Caxi's own window and unidentified focus are
excluded, as far as the application reports them.

No DLL injection, driver, administrator rights or network. The only synthetic input added by
these shortcuts is key code `0xE8` for a lone Alt. Antivirus reaction was not tested.

## Known limitations

- Typing protection is checked about every 0.5 s. A scroll key typed right after
  clicking into a field can still be consumed.
- Fields that UI Automation does not describe as text (some custom controls and
  terminals) are not recognised. Press Esc to leave scroll mode before typing.
- The build is not code-signed.

See [docs/security-audit-v2.md](docs/security-audit-v2.md).

## Supported versions

Only the latest release receives security fixes.

## For maintainers

- Enable *Private vulnerability reporting* in the repository settings
  (Settings > Code security) so the first reporting path above works.
- Releases are produced only by `.github/workflows/release.yml`; do not
  publish locally built binaries.
