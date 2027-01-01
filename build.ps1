# Builds ShortsCounter.exe with the C# compiler that ships with Windows.
Set-Location $PSScriptRoot
# With client.json (your Google "Desktop app" client) here, this builds the public version: people just sign in.
$client = @(); if (Test-Path client.json) { $client = "/resource:client.json,client.json"; "Building the public version" } else { "Building the personal version" }
$f = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
& "$f\csc.exe" /nologo /codepage:65001 /target:winexe /out:ShortsCounter.exe /win32manifest:app.manifest $client `
  /resource:Window.xaml,Window.xaml /resource:Connect.xaml,Connect.xaml `
  /lib:"$f\WPF" /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll `
  /r:System.Net.Http.dll /r:System.Security.dll /r:System.Web.Extensions.dll /r:System.Xml.dll /r:System.Xml.Linq.dll Program.cs YouTube.cs Comments.cs Updater.cs Version.cs
exit $LASTEXITCODE
