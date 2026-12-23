# Release build without the Windows user name or build folder inside icc2lut.exe.
# The C runtime is linked in, so the exe runs without the Visual C++ Redistributable.
# Usage (PowerShell, in the repo folder): .\build-release.ps1  -> dist\ holds the release assets.
$ErrorActionPreference = 'Stop'
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$repo = $PSScriptRoot
# CARGO_ENCODED_RUSTFLAGS (separator 0x1f) because the repo path may contain spaces.
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$cargo=/cargo", "--remap-path-prefix=$rustup=/rustup", "--remap-path-prefix=$repo=/src", '-Clink-arg=/PDBALTPATH:%_PDB%', '-Clink-arg=/Brepro', '-Ctarget-feature=+crt-static') -join [char]0x1f
cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$env:CARGO_ENCODED_RUSTFLAGS = $null
$dist = Join-Path $repo 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item "$repo\target\release\icc2lut.exe", "$repo\LICENSE", "$repo\THIRD-PARTY-LICENSES.txt" $dist -Force
$hash = (Get-FileHash "$dist\icc2lut.exe" -Algorithm SHA256).Hash.ToLower()
Set-Content "$dist\SHA256SUMS.txt" "$hash *icc2lut.exe`n" -NoNewline
& "$dist\icc2lut.exe" --version
Get-Content "$dist\SHA256SUMS.txt"
