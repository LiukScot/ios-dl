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
   ([ADR 0005](../adr/0005-built-in-torrent-engine.md)). Peers see the
   server's public address, so the page always shows whether a VPN is on and
   asks for confirmation before it starts a torrent without one.
3. **Homepage widget.** `GET /api/summary` read by a Homepage `customapi`
   widget ([widget](homepage-widget.md)), and the install on the owner's
   server.

Out of phase 1: user accounts, access from the internet, debrid services.

### Seeding

Part of step 2. The [feature inventory](feature-inventory.md#torrents) lists
what the user sees and the default values. The work has these constraints,
checked in the source of `librqbit` 9.1.0:

- `librqbit` has no ratio or time limit, so one-dl stops the torrent itself.
- Its uploaded total is not saved and restarts from zero after a pause or a
  restart. one-dl saves it, with the seeding time and the limits, in a separate
  `torrents` table.
- A torrent that is seeding does not take one of the `ONE_DL_PARALLEL` slots.
  Otherwise two finished torrents would block the queue.
- `librqbit` can be bound to one network interface. Binding it to the VPN's
  interface stops torrent traffic when the VPN drops.
- The peer port and the VPN interface are container settings, because they
  depend on the Docker setup. A VPN that forwards a changing port needs the
  engine restarted on each change.
- Seeding reads the original files: moving, renaming or deleting them stops it.

Out of the first version: scheduled speed limits, stopping idle torrents, a
limit on how many torrents seed at once, blocklists, a watched folder, and
encrypted peer connections, which `librqbit` does not offer.

## Phase 2: iOS app

A SwiftUI app for iPhone. Its first screen was built and tested on branch
`feat/home-queue` (pull request #1, closed without merging). Whether the app
runs yt-dlp on the device ([ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md))
or controls the phase 1 server is decided when phase 2 starts.
