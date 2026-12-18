# ADR 0004: Build the server first, the iOS app second

## Status

Accepted

## Date

2026-12-18

## Context

The project started as ios-dl, an iOS app that runs yt-dlp and gallery-dl on
the phone ([ADR 0002](0002-embedded-python-ytdlp-gallery-dl.md)). Its first
screen was built and tested on an iPhone (pull request #1). The owner then
widened the product: torrents, every special case such as Reddit GIFs, and a
widget on the Homepage dashboard of their home server, which already runs
Docker services reachable through Tailscale.

## Decision

- Rename the project one-dl.
- Phase 1 is a self-hosted server with a web interface, in one Docker
  container ([roadmap](../docs/roadmap.md)).
- The iOS app is phase 2. Pull request #1 is closed; its branch
  `feat/home-queue` is kept as the starting point.

## Alternatives rejected

- **Keep the iOS app first.** On iOS, yt-dlp cannot start ffmpeg or a
  JavaScript runtime, downloads stop in the background, and torrents are not
  practical. Every one of those is free on a server.
- **Build both at once.** Doubles the work before either is usable.
- **Keep the name ios-dl.** The product is no longer an iOS app. The name
  one-dl is also used by ellite/OneDL, a terminal tool for debrid services;
  the owner kept it because the products differ.

## Consequences

- [ADR 0002](0002-embedded-python-ytdlp-gallery-dl.md) rejected "a server that
  runs yt-dlp". That rejection held for a phone-only product; the server is now
  the owner's own machine, so logins do not leave their hardware.
- [ADR 0003](0003-sideloaded-unsigned-ipa.md) applies only to phase 2.
- The Swift rules in `AGENTS.md` are replaced by rules for Rust and TypeScript.
