# Builds the public version and publishes it as a GitHub release that installed apps can update to.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
Set-Location $PSScriptRoot
function Assert-Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed, so nothing more was done." } }
if (-not (Test-Path client.json)) { throw "client.json is missing. See RELEASING.md." }
$changes = git status --porcelain
if ($changes) { throw "Commit your other changes first." }
$f = "$PSScriptRoot\Version.cs"
[IO.File]::WriteAllText($f, ([IO.File]::ReadAllText($f) -replace 'Version\("[\d.]+"\)', "Version(`"$Version`")"))
& .\build.ps1; Assert-Ok "The build"
if (git status --porcelain) { git commit -am "Version $Version"; Assert-Ok "The commit" }
git push; Assert-Ok "The push"
gh release create "v$Version" ShortsCounter.exe --title "Shorts Counter $Version" --generate-notes; Assert-Ok "The release"
