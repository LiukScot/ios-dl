# Roadmap

Decided on 2026-12-18 ([ADR 0004](../adr/0004-server-first.md)).

## Phase 1: server

A Docker container with a web interface, installed first on the owner's
server. Work goes in this order, one pull request each after the docs:

1. **Queue and web downloads.** Rust server (axum, SQLite), React interface
   with the GoonCave design tokens, yt-dlp and gallery-dl in the image, link
   routing ([runtime](ytdlp-runtime.md)), per-site cookies, download of
   finished files from the browser, Docker image built in CI.
2. **Torrents.** Magnet links and `.torrent` files with the built-in engine
   ([ADR 0005](../adr/0005-built-in-torrent-engine.md)).
3. **Homepage widget.** `GET /api/summary` read by a Homepage `customapi`
   widget ([widget](homepage-widget.md)), and the install on the owner's
   server.

Out of phase 1: user accounts, access from the internet, debrid services.

## Phase 2: iOS app

A SwiftUI app for iPhone. Its first screen was built and tested on branch
`feat/home-queue` (pull request #1, closed without merging). Whether the app
runs yt-dlp on the device ([ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md))
or controls the phase 1 server is decided when phase 2 starts.
