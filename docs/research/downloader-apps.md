# Downloader apps

Web research done on 2026-12-18 to list the features ios-dl must have. The
resulting list is [docs/feature-inventory.md](../feature-inventory.md).
"Secondary" marks news or review sites rather than the project's own page;
**unverified** marks claims no source confirmed.

## Apps

| App | What it is | Platform | Uses yt-dlp | Source |
| --- | --- | --- | --- | --- |
| Seal | Material 3 front end for yt-dlp, GPL-3.0 | Android | yes | <https://github.com/JunkFood02/Seal> |
| YTDLnis | Downloader on yt-dlp, GPL-3.0 | Android 7+ | yes | <https://github.com/deniscerri/ytdlnis> |
| Palladium | On-device downloader with yt-dlp, gallery-dl, ffmpeg, PythonKit; GPL-3.0 | iOS 17+, App Store (stuck at 1.3.0) and sideload | yes | <https://github.com/tfourj/Palladium>, <https://getpalladium.app/> |
| cobalt | Web downloader and self-hostable API, AGPL-3.0 | web | **unverified** | <https://github.com/imputnet/cobalt> |
| Parabolic | yt-dlp front end, MIT | Linux, Windows, macOS | yes | <https://github.com/NickvisionApps/Parabolic> |
| Open Video Downloader | Electron front end for yt-dlp, AGPL-3.0 | desktop | yes | <https://github.com/jely2002/youtube-dl-gui> |
| Stacher | yt-dlp front end with a paid tier | desktop | yes | <https://stacher.io/> (details secondary) |
| 4K Video Downloader+ | Commercial, closed source | desktop, Android | **unverified** | <https://www.4kdownload.com/products/videodownloader> |
| JDownloader 2 | Java download manager | desktop | **unverified** | <https://jdownloader.org/jdownloader2> |

Other iOS projects: kewlbear/YoutubeDL (MIT, 2023), yt-dlp Shortcuts inside
a-Shell (SW-DLT, tucomel/yt-dlp-ios).

## Features by area

Only features with a source are listed. Full per-app details are in the
feature inventory's "Seen in" column.

- **Input:** share sheet (YTDLnis, Palladium); Shortcuts/Tasker (YTDLnis,
  Palladium); batch from a text file (YTDLnis); playlists (Seal, YTDLnis,
  Palladium, OVD, 4K+, Stacher); channel subscriptions (YTDLnis, 4K+).
- **Format:** quality (all); container (YTDLnis, Palladium, cobalt,
  Parabolic, OVD, 4K+); codec (cobalt, OVD); dub track (cobalt, 4K+);
  custom arguments (YTDLnis, Palladium, OVD); per-site rules (Palladium);
  presets (4K+ Smart Mode).
- **Audio:** audio only (all); formats mp3/ogg/wav/opus/flac/m4a (cobalt,
  Parabolic, OVD, 4K+); bitrate 8–320 kbps (cobalt); synced lyrics
  (YTDLnis); mute mode (cobalt); AI vocal removal (4K+).
- **Metadata:** embed (Seal, YTDLnis, cobalt, Parabolic, OVD); editor
  (YTDLnis); thumbnails (Seal, YTDLnis); subtitles (Seal, YTDLnis, cobalt,
  Parabolic, OVD, 4K+); chapters and split by chapter (YTDLnis);
  SponsorBlock (Seal, YTDLnis, OVD); DeArrow (YTDLnis).
- **Queue:** queue (YTDLnis, Palladium, OVD, 4K+, Stacher); parallel
  (YTDLnis, Parabolic, OVD); pause/resume (YTDLnis, OVD); retry, schedule,
  search (YTDLnis); background (YTDLnis, Palladium on iOS 26).
- **Saving:** file name templates (YTDLnis, Palladium, cobalt, Parabolic,
  OVD); folders by site or playlist, Nextcloud (YTDLnis). Save to Photos or
  Files: no source confirmed it for any app.
- **Accounts:** in-app sign-in (YTDLnis, Palladium sideload, 4K+); cookie
  file (Palladium, OVD); proxy (4K+); YouTube PO token (YTDLnis).
- **yt-dlp management:** auto-update (Seal, YTDLnis, Palladium, OVD);
  stable/nightly (Seal, YTDLnis, Palladium); pin and downgrade (YTDLnis,
  Palladium); terminal (YTDLnis); JS runtimes (YTDLnis, Palladium,
  Parabolic).
- **History:** history (Seal, YTDLnis, Palladium, 4K+); incognito (Seal,
  YTDLnis); logs (YTDLnis); player or gallery (YTDLnis, Palladium, 4K+).
- **Interface:** dynamic theme (Seal, YTDLnis); live notifications
  (YTDLnis); progress notifications (Seal, YTDLnis, OVD); translations
  (YTDLnis, Palladium, Parabolic).

## What users value

- Seal: easy to use; the common complaint is one download at a time
  (<https://itsfoss.com/news/seal/>, secondary).
- YTDLnis: the widest feature set; recommended as a daily tool
  (<https://www.reddit.com/r/revancedapp/comments/15tb7j3/>).
- Palladium: the only iOS app found with a yt-dlp package manager, share
  sheet, Shortcuts, cookies and per-site rules. Apple rejected its updates
  under guideline 5.2.3
  (<https://docs.getpalladium.app/app-store-patches>).
- Open Video Downloader: queue that balances parallel downloads.

## Security lesson

YTDLnis 1.8.4 and earlier accepted a `COMMAND` extra from shared intents and
passed it to yt-dlp, so a website could run code in the app. Fixed in
1.8.4.1-beta. Source:
<https://www.sonarsource.com/blog/ytdlnis-argument-injection-rce/>.
