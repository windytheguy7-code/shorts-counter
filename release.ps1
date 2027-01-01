# Builds the public version and publishes it as a GitHub release that installed apps can update to.
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
Set-Location $PSScriptRoot
function Assert-Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed, so nothing more was done." } }
$changes = git status --porcelain
if ($changes) { throw "Commit your other changes first." }
foreach ($n in "Cargo.toml", "Cargo.lock") {   # the app's own version, not its libraries'
    $f = "$PSScriptRoot\$n"; $find = '(name = "ShortsCounter"\r?\nversion = ")[\d.]+"'
    $text = [IO.File]::ReadAllText($f); if ($text -notmatch $find) { throw "Couldn't find the version in $n." }
    [IO.File]::WriteAllText($f, ($text -replace $find, "`${1}$Version`""))
}
New-Item -ItemType Directory -Force dist | Out-Null   # a separate folder, so your own copy can stay open
& .\build.ps1 -Out dist\ShortsCounter.exe; Assert-Ok "The build"
if (git status --porcelain) { git commit -am "Version $Version"; Assert-Ok "The commit" }
git push; Assert-Ok "The push"
gh release create "v$Version" dist\ShortsCounter.exe --title "Shorts Counter $Version" --generate-notes; Assert-Ok "The release"
