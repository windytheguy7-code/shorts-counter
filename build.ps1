# Builds ShortsCounter.exe with the C# compiler that ships with Windows.
param([string]$Out = "ShortsCounter.exe")
Set-Location $PSScriptRoot
# With api-key.txt here, the app carries that YouTube key, so everyone who uses it can read comments.
$client = @(); if (Test-Path api-key.txt) { $client = "/resource:api-key.txt,api-key.txt"; "Building with a shared key" } else { "Building without a shared key" }
$f = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
& "$f\csc.exe" /nologo /codepage:65001 /target:winexe "/out:$Out" /win32manifest:app.manifest /win32icon:icon\app.ico $client `
  /resource:Window.xaml,Window.xaml `
  /lib:"$f\WPF" /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll `
  /r:System.Net.Http.dll /r:System.Security.dll /r:System.Web.Extensions.dll /r:System.Xml.dll /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Xml.Linq.dll Program.cs YouTube.cs Comments.cs Settings.cs Neon.cs Updater.cs Version.cs
exit $LASTEXITCODE
