# ADR 0001: Build from scratch instead of forking Palladium

## Status

Accepted

## Date

2026-12-18

## Context

The owner wants an iOS downloader for many sites, built on yt-dlp, with every
feature of the popular downloader apps and an iOS 26 Liquid Glass design.

Palladium (<https://github.com/tfourj/Palladium>) is an open-source iOS app
that already runs yt-dlp, gallery-dl and ffmpeg on the device through
PythonKit, and updates yt-dlp with its own package manager. Licence GPL-3.0;
Swift and Python; v1.5.2 released on 2026-12-08. The owner uses it today.

## Decision

Build the app (then ios-dl, now one-dl) from scratch. Palladium's source may be read to learn how it
solved a problem, but its code is not copied.

## Alternatives rejected

- **Fork Palladium.** It would skip the riskiest work (embedded Python,
  updates, ffmpeg, JavaScript runtimes). Rejected by the owner: the app's
  code and design should be our own, and a fork drifts away from upstream as
  the interface is redesigned. A fork would also have to stay GPL-3.0.
- **Contribute to Palladium.** No fork to maintain, but its design and
  priorities belong to its author.
- **Start from kewlbear/YoutubeDL** (MIT). Unmaintained since 2023-07-30.

## Consequences

- The four runtime risks in [docs/ytdlp-runtime.md](../docs/ytdlp-runtime.md#open-risks)
  must be proved on a real iPhone before features are built on them.
- Copying Palladium code would make one-dl GPL-3.0. The app licence is not
  decided yet.
