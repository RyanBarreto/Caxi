<#
Caxi - local build helper (Rust MSVC x64). Windows PowerShell 5.1 and PowerShell 7.

Usage, from any folder:
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-local.ps1

Checks the prerequisites, runs fmt, clippy, tests and the release build, and
stops at the first failure. It needs no administrator rights and changes no
global setting. It installs nothing, never touches Windows Security and uploads
nothing (cargo downloads crates from crates.io).

Writes: build-local-log.txt, target\ and dist\ inside the project.
The log contains local paths (and so your user name); review it before sharing.
#>

$ErrorActionPreference = 'Stop'
$Target = 'x86_64-pc-windows-msvc'
$MinRust = [version]'1.95.0'

# Project root: the parent of scripts\, or the folder holding this script.
$Root = $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $Root 'Cargo.toml'))) {
    $Root = Split-Path -Parent $Root
}
if (-not (Test-Path -LiteralPath (Join-Path $Root 'Cargo.toml'))) {
    Write-Host 'ERROR: Cargo.toml not found next to this script or in its parent folder.' -ForegroundColor Red
    exit 1
}

$LogPath = Join-Path $Root 'build-local-log.txt'
$Log = New-Object System.IO.StreamWriter($LogPath, $false, (New-Object System.Text.UTF8Encoding($true)))
$Log.AutoFlush = $true

function Say([string]$Text, [string]$Color = 'Gray') {
    Write-Host $Text -ForegroundColor $Color
    $Log.WriteLine($Text)
}

# Runs a native command, logs all its output and returns it with the exit code.
# cargo writes progress to stderr: with ErrorActionPreference = Stop, Windows
# PowerShell 5.1 would treat that as a failure, so it is relaxed here only.
function Invoke-Native([string]$Command, [string[]]$Arguments) {
    $ErrorActionPreference = 'Continue'
    $global:LASTEXITCODE = $null
    $lines = New-Object System.Collections.Generic.List[string]
    & $Command @Arguments 2>&1 | ForEach-Object {
        $line = "$_"
        $lines.Add($line)
        Say $line
    }
    $code = $global:LASTEXITCODE
    if ($null -eq $code) { $code = -1 }
    return [pscustomobject]@{ Code = $code; Lines = $lines.ToArray() }
}

function Step([string]$Name, [string[]]$Arguments) {
    Say "`n=== $Name ===" 'Cyan'
    Say ('> cargo ' + ($Arguments -join ' '))
    $r = Invoke-Native 'cargo' $Arguments
    if ($r.Code -ne 0) { throw "$Name failed (exit code $($r.Code))." }
}

function Test-Prerequisites {
    $missing = New-Object System.Collections.Generic.List[string]

    if (-not (Get-Command rustc -CommandType Application -ErrorAction SilentlyContinue)) {
        $missing.Add('Rust (rustc): install rustup from https://rustup.rs, then open a new terminal.')
    } else {
        $r = Invoke-Native 'rustc' @('-vV')
        if ($r.Code -ne 0) {
            $missing.Add('A working Rust toolchain: "rustc -vV" failed. Run: rustup toolchain install stable-x86_64-pc-windows-msvc')
        } else {
            # rustc -vV prints several lines: pick each field from its own line.
            $hostName = $r.Lines | ForEach-Object { if ($_ -match '^host:\s*(\S+)') { $Matches[1] } } | Select-Object -First 1
            $release = $r.Lines | ForEach-Object { if ($_ -match '^release:\s*(\d+\.\d+\.\d+)') { $Matches[1] } } | Select-Object -First 1
            if ($hostName -ne $Target) {
                $missing.Add("Rust MSVC x64: the active host is '$hostName'. In this terminal only, run: `$env:RUSTUP_TOOLCHAIN = 'stable-$Target'")
            }
            if (-not $release -or [version]$release -lt $MinRust) {
                $missing.Add("Rust $MinRust or newer (found '$release'). Run: rustup update stable")
            }
        }
    }

    if (-not (Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue)) {
        $missing.Add('Cargo: installed together with Rust by rustup.')
    } else {
        if ((Invoke-Native 'cargo' @('-V')).Code -ne 0) { $missing.Add('A working Cargo: "cargo -V" failed.') }
        if ((Invoke-Native 'cargo' @('fmt', '--version')).Code -ne 0) { $missing.Add('rustfmt. Run: rustup component add rustfmt') }
        if ((Invoke-Native 'cargo' @('clippy', '--version')).Code -ne 0) { $missing.Add('Clippy. Run: rustup component add clippy') }
    }

    $programFiles = ${env:ProgramFiles(x86)}
    if (-not $programFiles) { $programFiles = $env:ProgramFiles }
    $vsPath = $null
    $vswhere = Join-Path $programFiles 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $r = Invoke-Native $vswhere @('-latest', '-products', '*', '-requires',
            'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath')
        if ($r.Code -eq 0) { $vsPath = $r.Lines | Where-Object { $_.Trim() } | Select-Object -First 1 }
    }
    if (-not $vsPath) {
        $missing.Add('MSVC C++ x64 tools: install "Build Tools for Visual Studio" with the workload "Desktop development with C++".')
    }

    $kitBin = Join-Path $programFiles 'Windows Kits\10\bin'
    $rc = $null
    if (Test-Path -LiteralPath $kitBin) {
        $rc = Get-ChildItem -Path (Join-Path $kitBin '*\x64\rc.exe') -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    if (-not $rc) {
        $missing.Add('Windows 10/11 SDK (rc.exe): select it in the same Visual Studio workload.')
    }

    return $missing.ToArray()
}

# Basic checks on the file itself: x64 PE, and no dependency on the VC++ runtime.
function Test-Executable([string]$Path) {
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 512 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) { throw 'The output is not a Windows executable.' }
    $pe = [System.BitConverter]::ToInt32($bytes, 0x3C)
    if ([System.BitConverter]::ToUInt16($bytes, $pe + 4) -ne 0x8664) { throw 'The executable is not x64.' }
    $text = [System.Text.Encoding]::ASCII.GetString($bytes)
    if ($text -match '(?i)vcruntime\d+\.dll') { throw 'The executable depends on the VC++ runtime DLL: the static CRT was not applied.' }
}

$exitCode = 1
$savedFlags = @{}
$pushed = $false
try {
    Say "Caxi local build - $(Get-Date -Format o)"
    Say "Project root: $Root"
    Say "PowerShell $($PSVersionTable.PSVersion)"
    if ($env:OS -ne 'Windows_NT') { throw 'This script runs on Windows only.' }

    # These variables would override .cargo\config.toml (static C runtime).
    # Cleared for this run only and restored at the end.
    foreach ($name in 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS') {
        $value = [Environment]::GetEnvironmentVariable($name)
        if ($null -ne $value) {
            $savedFlags[$name] = $value
            [Environment]::SetEnvironmentVariable($name, $null)
            Say "Note: $name is ignored during this build." 'Yellow'
        }
    }

    Push-Location -LiteralPath $Root
    $pushed = $true

    $version = $null
    foreach ($line in Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml')) {
        if ($line -match '^version\s*=\s*"([^"]+)"') { $version = $Matches[1]; break }
    }
    if (-not $version) { throw 'Could not read the version from Cargo.toml.' }

    # Never leave an older result around that could be mistaken for this build.
    $dist = Join-Path $Root 'dist'
    $outExe = Join-Path $dist "caxi-v$version.exe"
    $sums = Join-Path $dist 'SHA256SUMS.txt'
    foreach ($old in $outExe, $sums) {
        if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Force }
    }

    Say "`n=== Prerequisites ===" 'Cyan'
    $missing = @(Test-Prerequisites)
    if ($missing.Count -gt 0) {
        Say "`nMissing dependencies:" 'Red'
        foreach ($m in $missing) { Say "  - $m" 'Red' }
        throw 'Install the items above and run the script again.'
    }

    $targetDir = Join-Path $Root 'target'
    Step 'cargo fmt --check' @('fmt', '--all', '--', '--check')
    Step 'cargo clippy' @('clippy', '--workspace', '--all-targets', '--locked', '--target', $Target,
        '--target-dir', $targetDir, '--', '-D', 'warnings')
    Step 'cargo test' @('test', '--workspace', '--locked', '--target', $Target, '--target-dir', $targetDir)
    Step 'cargo build --release' @('build', '--release', '--locked', '-p', 'caxi', '--target', $Target,
        '--target-dir', $targetDir)

    $built = Join-Path $targetDir "$Target\release\caxi.exe"
    if (-not (Test-Path -LiteralPath $built)) { throw "caxi.exe was not produced at $built" }
    Test-Executable $built

    $info = (Get-Item -LiteralPath $built).VersionInfo
    if ($info.ProductVersion -and $info.ProductVersion.Trim() -ne $version) {
        throw "Executable version '$($info.ProductVersion)' differs from Cargo.toml '$version'."
    }

    if (-not (Test-Path -LiteralPath $dist)) { New-Item -ItemType Directory -Path $dist | Out-Null }
    Copy-Item -LiteralPath $built -Destination $outExe
    $hash = (Get-FileHash -LiteralPath $outExe -Algorithm SHA256).Hash.ToLower()
    [System.IO.File]::WriteAllText($sums, "$hash  caxi-v$version.exe`n")

    Say "`n=== Result ===" 'Green'
    Say "File:        $outExe"
    Say "Product:     $($info.ProductName) - $($info.FileDescription)"
    Say "Version:     $version (file version $($info.FileVersion))"
    Say "Size:        $((Get-Item -LiteralPath $outExe).Length) bytes"
    Say "SHA-256:     $hash"
    Say 'Local, unofficial build. Next: docs\testing-windows.md, sections S and T.'
    $exitCode = 0
}
catch {
    Say "`nERROR: $($_.Exception.Message)" 'Red'
    $Log.WriteLine($_.ScriptStackTrace)
}
finally {
    if ($pushed) { Pop-Location }
    foreach ($name in $savedFlags.Keys) { [Environment]::SetEnvironmentVariable($name, $savedFlags[$name]) }
    $Log.Close()
    Write-Host "Log saved to $LogPath"
}
exit $exitCode
