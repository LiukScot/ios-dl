# Roadmap

Decided on 2026-12-18 ([ADR 0004](../adr/0004-server-first.md)).

## Phase 1: server

A Docker container with a web interface, installed first on the owner's
server. Work goes in this order. Steps 2 to 4 share one pull request; the
others get one each:

1. **Queue and web downloads.** Rust server (axum, SQLite), React interface
   with the GoonCave design tokens, yt-dlp and gallery-dl in the image, link
   routing ([runtime](ytdlp-runtime.md)), per-site cookies, download of
   finished files from the browser, Docker image built in CI.
2. **Torrents.** Magnet links and `.torrent` files with the built-in engine
   ([ADR 0005](../adr/0005-built-in-torrent-engine.md)). Peers see the
   server's public address, so the page always shows whether a VPN is on and
   asks for confirmation before it starts a torrent without one
   ([how it works](torrents.md)).
3. **yt-dlp and gallery-dl updates.** New versions install by themselves and
   Settings shows the versions in use ([runtime](ytdlp-runtime.md#updates-of-yt-dlp-and-gallery-dl)).
   It ships before the install on the owner's server, because sites break old
   versions.
4. **Homepage widget.** `GET /api/summary` read by a Homepage `customapi`
   widget ([widget](homepage-widget.md)), and the install on the owner's
   server. Built and installed.

5. **Choose what to download.** Built: quality, container, audio only, audio
   format, last choices ([how it works](ytdlp-runtime.md#choices-for-a-link)).
   Left: codec choice, audio language / dub track, bitrate, video without
   audio, presets, per-site rules.
6. **Many links.** Built: playlists and channels, many links pasted at once,
   parallel downloads in Settings, search the queue
   ([how it works](ytdlp-runtime.md#playlists-and-many-links)). Left: import a
   file of links, schedule, subscriptions.
7. **What goes in the file.** Built: metadata, thumbnail, chapters
   ([how it works](ytdlp-runtime.md#what-goes-in-the-file)). Left: subtitle
   languages, split by chapter, SponsorBlock, DeArrow titles, synced lyrics, metadata editor, file name
   template, folders by site or playlist.
8. **History and library.** Built: history, incognito, player and gallery, logs,
   errors that say what to do ([what each does](feature-inventory.md#history-and-library)).
9. **Advanced.** Proxy, YouTube PO token, stable and nightly channels, pin and
   roll back, Nextcloud upload, custom yt-dlp arguments, terminal.

Decision open before step 9: custom yt-dlp arguments and the terminal let anyone
who opens the page run programs on the server (`--exec`), because one-dl has no
login. `AGENTS.md` §9 forbids the interface to set yt-dlp options.

Out of phase 1: user accounts, access from the internet, debrid services.

## Phase 2: iOS app

A SwiftUI app for iPhone. Its first screen was built and tested on branch
`feat/home-queue` (pull request #1, closed without merging). Whether the app
runs yt-dlp on the device ([ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md))
or controls the phase 1 server is decided when phase 2 starts.
