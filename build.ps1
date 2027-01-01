# Builds ShortsCounter.exe. Needs Rust from https://rustup.rs (the windows-gnu one is enough).
param([string]$Out = "ShortsCounter.exe")
Set-Location $PSScriptRoot
if (Test-Path api-key.txt) { "Building with a shared key" } else { "Building without a shared key" }
$cargo = Get-Command cargo -ErrorAction SilentlyContinue; $cargo = if ($cargo) { $cargo.Source } else { "$env:USERPROFILE\.cargo\bin\cargo.exe" }
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\shorts-counter-build"   # a short path, because Windows limits long ones
# Without this, the finished app would contain this PC's folder names, and so the person's user name.
$home1 = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$home1=cargo", "--remap-path-prefix=$PSScriptRoot=app", "--remap-path-prefix=$env:CARGO_TARGET_DIR=build", "--remap-path-prefix=$env:USERPROFILE=home") -join [char]0x1f
& $cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force (Split-Path -Parent ([IO.Path]::GetFullPath("$PSScriptRoot\$Out"))) | Out-Null
$made = "$env:CARGO_TARGET_DIR\release\ShortsCounter.exe"
$text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($made))
if ($text.IndexOf("\$env:USERNAME\", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "The app contains this PC's user name, so it wasn't kept." }
Copy-Item "$env:CARGO_TARGET_DIR\release\ShortsCounter.exe" $Out -Force
