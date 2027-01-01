# Releasing

## Optional: comments for everyone

Releases work without a key, but then only views and likes show. To add comments and a more reliable source, save a YouTube Data API v3 key here as `api-key.txt`. Git ignores it. It gets built into the exe so people can use the app without a key of their own.

Anyone determined can pull the key out of the exe, so use a key made only for this app and restrict it to **YouTube Data API v3**. If someone misuses it, delete it in Google Cloud and release a version with a new one. Never use a key from a project with billing or other services you care about.

Everyone shares the key's daily allowance (10,000 units by default). The app uses about 2 units every 15 minutes, plus 1 to 4 when someone reads comments. When it runs out, the app falls back to YouTube's public feed.

## Every version

```powershell
.\release.ps1 -Version 1.0.1
```

This builds the app, commits the version number, and publishes the release. Open apps offer the update within 6 hours, or when someone clicks **Check for updates**.
