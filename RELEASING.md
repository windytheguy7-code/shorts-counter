# Releasing

## Once

1. In [Google Cloud](https://console.cloud.google.com/auth/overview), use one project with **YouTube Data API v3** turned on.
2. Set the audience to **External**.
3. Under **Data access**, add `youtube.readonly` and `youtube.force-ssl`.
4. Under **Clients**, create a **Desktop app** client and download its JSON file.
5. Save that file here as `client.json`. Git ignores it. It gets built into the exe, which is how Google's desktop sign-in works. **Never put an API key in the app.**
6. While the project is in testing, only test users you add can sign in. To let anyone in, publish it under **Audience** and submit it for verification. Until Google verifies it, people see a warning and the number of users is capped.

Everyone shares the project's daily YouTube allowance (10,000 units by default). The app uses about 2 units per refresh every 15 minutes, plus 50 for each reply. If that runs short, apply to YouTube for more.

## Every version

```powershell
.\release.ps1 -Version 1.0.1
```

This builds the public version, commits the version number, and publishes the release. Open apps offer the update within 6 hours, or when someone clicks **Check for updates**.
