# Shorts Counter

A Windows app that turns your YouTube Shorts into a neon city. Every Short is a tower, and every lit window is views. It keeps your total views and likes up to date while it's open. Full-length videos get their own tab, with separate totals.

## Get it

Download `ShortsCounter.exe` from the [latest release](https://github.com/windytheguy7-code/shorts-counter/releases/latest), run it, and paste your channel link. There is no sign-in. It needs Windows 10 or 11 and nothing else.

The button at the top of the window checks for updates and installs them.

The numbers come from YouTube's public feed, which covers your newest 15 Shorts and newest 15 videos, refreshes about every 15 minutes, and is sometimes down. The app keeps your last numbers and tries again by itself.

For steadier numbers, click **Add a key** and follow the steps to make your own free YouTube key. That also adds comments and counts everything on the channel.

In **Settings** you can have it open with your PC and change the background to another scene or your own picture, pick the Classic or Neon city look, show views as buildings or a bar graph, and choose the colors.

It only shows what is already public on YouTube. See the [privacy policy](PRIVACY.md).

## Build it

The app is written in Rust. Install [Rust](https://rustup.rs) (the `stable-x86_64-pc-windows-gnu` version is enough), then run `build.ps1`. See [RELEASING.md](RELEASING.md) for the public version.

Shorts Counter is not made or endorsed by YouTube or Google.
