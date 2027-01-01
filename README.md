# Shorts Counter

A Windows app that turns your YouTube Shorts into a neon city. Every Short is a tower, and every lit window is views. It keeps your total views, likes and comments up to date, and you can answer comments without leaving the app.

## Get it

Download `ShortsCounter.exe` from the [latest release](https://github.com/windytheguy7-code/shorts-counter/releases/latest), run it, and sign in with Google. It needs Windows 10 or 11 and nothing else. If there is no release yet, the public version isn't ready.

The button at the top of the window checks for updates and installs them.

## What it can access

- **Totals** use read-only access to your YouTube account.
- **Comments** are off until you turn them on. Google's permission for that covers managing your YouTube account. The app uses it only to read comments and post replies you send.

See the [privacy policy](PRIVACY.md).

## Build it

Run `build.ps1`. It uses the C# compiler that comes with Windows. See [RELEASING.md](RELEASING.md) for the public version.

Shorts Counter is not made or endorsed by YouTube or Google.
