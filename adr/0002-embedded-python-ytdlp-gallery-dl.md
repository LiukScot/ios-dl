# ADR 0002: Embedded Python with yt-dlp and gallery-dl

## Status

Accepted for phase 2 only. Phase 1 is a server
([ADR 0004](0004-server-first.md)).

## Date

2026-12-18

## Context

ios-dl must download from many sites and keep working as the sites change.
yt-dlp has about 1,800 site extractors and is updated very often; it is
written in Python. It does not save images: a Reddit GIF post fails with
`Unsupported URL` ([Reddit](../docs/sites/reddit.md)). gallery-dl covers
images, GIFs and galleries and is also pure Python.

## Decision

Embed a CPython interpreter in the app and run yt-dlp for video and audio
and gallery-dl for images, GIFs and galleries. The app updates both by
itself, after checking their checksums. Design:
[docs/ytdlp-runtime.md](../docs/ytdlp-runtime.md).

## Alternatives rejected

- **A server that runs yt-dlp** (like cobalt). Needs a machine that is always
  on, and the user's logins would pass through it.
- **Rewrite the extractors in Swift.** Too large, and it would have to follow
  every site change by hand.
- **yt-dlp only.** Leaves out images and GIFs, the case that started this
  project.

## Consequences

- The app cannot go to the App Store or TestFlight: guideline 2.5.2 forbids
  downloading executable code ([ADR 0003](0003-sideloaded-unsigned-ipa.md)).
- ffmpeg and the JavaScript runtime cannot run as separate programs on iOS;
  merging uses AVFoundation and YouTube uses a WebKit plugin.
- gallery-dl is GPL-2.0-only, which constrains the app licence when the app
  is distributed.
