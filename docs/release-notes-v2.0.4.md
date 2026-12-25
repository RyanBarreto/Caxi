# Caxi 2.0.4

A security, privacy and reliability release. No features were added or removed.

## Downloads

| File | Contents |
|---|---|
| [caxi-v2.0.4.exe](https://github.com/RyanBarreto/Caxi/releases/download/v2.0.4/caxi-v2.0.4.exe) | Portable app for Windows 10 and 11, x64. No installer, no administrator rights |
| [caxi-source-v2.0.4.zip](https://github.com/RyanBarreto/Caxi/releases/download/v2.0.4/caxi-source-v2.0.4.zip) | Source code of the same commit |
| [SHA256SUMS.txt](https://github.com/RyanBarreto/Caxi/releases/download/v2.0.4/SHA256SUMS.txt) | SHA-256 checksums of the two files above |

## Changes

- Typing protection: scroll mode takes keys only after confirming that no text field has the focus.
- Keyboard hook: fixes for keys that could stay stuck or keep scrolling, and a watchdog if Caxi stops responding.
- Settings and profile changes apply to a running scroll mode.
- Privacy: the log no longer records element names or lines of an invalid configuration file.
- Built with Rust MSVC and a statically linked C runtime.

## Verify your download

```powershell
Get-FileHash .\caxi-v2.0.4.exe -Algorithm SHA256
```

Compare the result with the matching line in `SHA256SUMS.txt`. With the
[GitHub CLI](https://cli.github.com/) you can also check the build provenance:

```powershell
gh attestation verify .\caxi-v2.0.4.exe --repo RyanBarreto/Caxi
```

## Good to know

- The executable is not code-signed, so Windows SmartScreen may warn about it. Some antivirus
  engines may flag programs that use keyboard hooks. Do not disable protection or add
  exclusions; verify the file or build it from source.
- After clicking into a text field, a scroll key can still be consumed for about half a second.
- Some custom controls and terminals are not recognised as text fields.

Full details: [CHANGELOG](https://github.com/RyanBarreto/Caxi/blob/v2.0.4/CHANGELOG.md) ·
[Security policy](https://github.com/RyanBarreto/Caxi/blob/v2.0.4/SECURITY.md)
