# Feature inventory

Every feature ios-dl must have. The list is the union of the features of
Seal, YTDLnis, Palladium, cobalt, Parabolic, Open Video Downloader,
4K Video Downloader+ and Stacher, with the sources in
[docs/research/downloader-apps.md](research/downloader-apps.md).
A feature added to the product must be added here in the same change, and
its status updated when it ships.

Status: `planned` (nothing built), `partial`, `done`.
The `partial` rows exist only on the Home screen with sample data: no file is
downloaded yet ([docs/home.md](home.md)).

## Input

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Share sheet | YTDLnis, Palladium | Share a link from Safari or another app and the download starts. | planned |
| Clipboard detection | — | Opening the app with a supported link on the clipboard offers to download it. | planned |
| Shortcuts actions | YTDLnis (Tasker), Palladium | A Shortcuts action takes a URL and starts a download. It cannot set yt-dlp options. | planned |
| Paste a link | all | Paste a link in the app and download it. | partial |
| Batch from a list | YTDLnis | Paste or import many links and queue them all. | planned |
| Playlists and channels | Seal, YTDLnis, Palladium, OVD, 4K+, Stacher | Download a whole playlist or pick items from it. | planned |
| Subscriptions | YTDLnis, 4K+ | Follow a channel or playlist and get new uploads downloaded. | planned |

## Format and quality

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Quality choice | all | Pick a resolution; the default is the best available. | planned |
| Container choice | YTDLnis, Palladium, cobalt, Parabolic, OVD, 4K+ | Pick mp4, webm or mkv. | planned |
| Codec choice | cobalt, OVD | Pick H.264, VP9 or AV1. | planned |
| Audio language / dub track | cobalt, 4K+ | Pick the audio track language. | planned |
| Presets | 4K+ (Smart Mode) | Save a format choice and reuse it with one tap. | planned |
| Per-site rules | Palladium | Set default options for one site. | planned |
| Custom yt-dlp arguments | YTDLnis, Palladium, OVD | Add arguments in Settings. Never accepted from external input. | planned |

## Audio

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Audio only | all | Download only the audio. | planned |
| Audio format | cobalt, Parabolic, OVD, 4K+ | mp3, m4a, opus, flac or wav. | planned |
| Bitrate | cobalt | Pick the bitrate. | planned |
| Synced lyrics (`.lrc`) | YTDLnis | Fetch and save lyrics with the track. | planned |
| Video without audio | cobalt | Save the video track only. | planned |

## Metadata

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Embed metadata | Seal, YTDLnis, cobalt, Parabolic, OVD | Title, artist and date are in the saved file. | planned |
| Metadata editor | YTDLnis | Edit the metadata before saving. | planned |
| Thumbnail | Seal, YTDLnis | Embed the thumbnail or save it apart. | planned |
| Subtitles | Seal, YTDLnis, cobalt, Parabolic, OVD, 4K+ | Pick languages; embed or save them. | planned |
| Chapters | YTDLnis | Embed chapters, or split the file by chapter. | planned |
| SponsorBlock | Seal, YTDLnis, OVD | Remove sponsor segments or mark them as chapters. | planned |
| DeArrow titles | YTDLnis | Use the community title instead of the clickbait one. | planned |

## Queue

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Queue | YTDLnis, Palladium, OVD, 4K+, Stacher | Several downloads wait and run in order. | partial |
| Parallel downloads | YTDLnis, Parabolic, OVD | Set how many run at once. | planned |
| Pause and resume | YTDLnis, OVD | Pause a download and resume it later. | partial |
| Retry | YTDLnis | Retry a failed or cancelled download. | planned |
| Schedule | YTDLnis | Start a download at a date and time. | planned |
| Search the queue | YTDLnis | Find a download by title. | planned |
| Background downloads | YTDLnis, Palladium | A download continues when the app is in the background. | planned |

## Saving

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Save to Photos | — | Videos, images and GIFs go to Photos; GIFs stay animated. | planned |
| Save to Files | — | Any file goes to a folder the user picked. | planned |
| File name template | YTDLnis, Palladium, cobalt, Parabolic, OVD | Set a template and see a preview of the name. | planned |
| Folders by site or playlist | YTDLnis | Files are sorted into folders automatically. | planned |
| Nextcloud upload | YTDLnis | Send the file to a Nextcloud folder. | planned |

## Accounts

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Sign in inside the app | YTDLnis, Palladium (sideload), 4K+ | Sign in to a site in an in-app browser; its cookies are kept. | planned |
| Import `cookies.txt` | Palladium, OVD | Import a Netscape cookie file. | planned |
| Proxy | 4K+ | Route downloads through a proxy. | planned |
| YouTube PO token | YTDLnis | YouTube formats that need a PO token download. | planned |

## yt-dlp and gallery-dl

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Automatic updates | Seal, YTDLnis, Palladium, OVD | A new version installs by itself after its checksum passes. | planned |
| Stable and nightly channels | Seal, YTDLnis, Palladium | Choose the channel. | planned |
| Pin and roll back | YTDLnis, Palladium | Keep a version, or go back to an earlier one. | planned |
| Terminal | YTDLnis | Run yt-dlp commands by hand. | planned |

## History and library

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| History | Seal, YTDLnis, Palladium, 4K+ | See past downloads and open them. | planned |
| Incognito | Seal, YTDLnis | Download without adding to the history. | planned |
| Logs | YTDLnis | Read and export the log of a download. Cookies and URLs are redacted. | planned |
| Player and gallery | YTDLnis, Palladium, 4K+ | Play or view saved media in the app. | planned |

## Interface

| Feature | Seen in | Acceptance check | Status |
| --- | --- | --- | --- |
| Liquid Glass design | — | Native iOS 26 look; works with Reduce Transparency and Reduce Motion. | partial |
| Progress notifications | Seal, YTDLnis, OVD | A notification says when a download ends or fails. | planned |
| Live Activity | YTDLnis (live notifications) | Progress shows on the Lock Screen and in the Dynamic Island. | planned |
| Widgets | — | A widget shows the queue or pastes a link. | planned |
| Translations | YTDLnis, Palladium, Parabolic | The app is in English and Italian at least. | partial |
| Haptic feedback | — | Every tap vibrates briefly; a refused action vibrates differently. | partial |
| Errors that say what to do | — | A failed download says what failed, why, and offers the fix (sign in, retry, update). | planned |
