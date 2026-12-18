# Product

<!-- impeccable:product-schema 1 -->

## Platform

ios

A native SwiftUI app for iPhone, iOS 26 or later, using the system's Liquid Glass design language. It is sideloaded, not distributed on the App Store ([ADR 0003](adr/0003-sideloaded-unsigned-ipa.md)).

## Users

The owner, and people like them, who save media from the web on an iPhone: videos, audio, images and GIFs from Reddit, YouTube, X, Instagram, TikTok and the other sites yt-dlp and gallery-dl support. Today they use Palladium, Seal-like desktop tools or Shortcuts, and hit sites those tools cannot save (for example a Reddit GIF that plays as a video and offers no download).

Open: other audiences were not named yet.

## Product Purpose

ios-dl saves any media a link points to into Photos or Files, from the share sheet, in the best quality the site offers, with the user's own logins. Success is never having to look for another app or a website to save something.

## Positioning

- Runs on the device: yt-dlp and gallery-dl run inside the app, with no server in between ([ADR 0002](adr/0002-embedded-python-ytdlp-gallery-dl.md)).
- Keeps up with the sites by itself: the app updates yt-dlp and gallery-dl without a new app build.
- Every feature of the best downloader apps, in one place ([feature inventory](docs/feature-inventory.md)).
- Built from scratch, not a fork of Palladium ([ADR 0001](adr/0001-build-from-scratch.md)).

## Operating Context

- Input comes from the share sheet, the clipboard, Shortcuts or a pasted link. The user is usually in another app and wants to go back to it quickly.
- Downloads can be long; iOS suspends the app in the background, so transfers go through a background `URLSession` ([runtime](docs/ytdlp-runtime.md)).
- Builds are unsigned `.ipa` files from GitHub Actions; the owner signs and installs them with a sideload provider.

## Capabilities and Constraints

- Sites: what yt-dlp supports, plus images, GIFs and galleries through gallery-dl. Reddit specifics: [docs/sites/reddit.md](docs/sites/reddit.md).
- No subprocesses on iOS: ffmpeg and the JavaScript runtime yt-dlp needs for YouTube must run inside the app. Open risks: [docs/ytdlp-runtime.md](docs/ytdlp-runtime.md#open-risks).
- Logins are kept as cookies in the Keychain and never leave the device except to the site they belong to.
- External input (shared links, Shortcuts, clipboard) never sets yt-dlp options.

## Brand Commitments

- Name: ios-dl, in the family of yt-dlp and gallery-dl.
- Look: sleek and modern, iOS 26 Liquid Glass.
- Style: the iOS standard, chosen on 2026-12-18 over a timetable look and a Polaroid look. Screens use the system components (grouped lists, tab bar, toolbars, sheets) and match the care of Apple's own apps such as Files, Music and Podcasts. No custom visual theme.
- Open: voice and tone were not decided yet.

## Evidence on Hand

- Research on other downloader apps: [docs/research/downloader-apps.md](docs/research/downloader-apps.md).
- Research on running yt-dlp on iOS: [docs/research/ytdlp-on-ios.md](docs/research/ytdlp-on-ios.md).
- No screenshots, users or press exist yet. Do not invent them.

## Product Principles

1. One tap from the share sheet to a saved file.
2. The site's best quality by default; every choice is available but never required.
3. The user's logins and downloads stay on their device.
4. When something cannot be saved, say what, why, and what the user can do.
