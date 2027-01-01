# Builds the public version and publishes it as a GitHub release that installed apps can update to.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
Set-Location $PSScriptRoot
function Assert-Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed, so nothing more was done." } }
$changes = git status --porcelain
if ($changes) { throw "Commit your other changes first." }
$f = "$PSScriptRoot\Version.cs"
[IO.File]::WriteAllText($f, ([IO.File]::ReadAllText($f) -replace 'Version\("[\d.]+"\)', "Version(`"$Version`")"))
New-Item -ItemType Directory -Force dist | Out-Null   # a separate folder, so your own copy can stay open
& .\build.ps1 -Out dist\ShortsCounter.exe; Assert-Ok "The build"
if (git status --porcelain) { git commit -am "Version $Version"; Assert-Ok "The commit" }
git push; Assert-Ok "The push"
gh release create "v$Version" dist\ShortsCounter.exe --title "Shorts Counter $Version" --generate-notes; Assert-Ok "The release"
