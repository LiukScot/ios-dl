# ADR 0003: Sideloaded unsigned IPA built on GitHub Actions

## Status

Accepted for phase 2 only. Phase 1 is a server
([ADR 0004](0004-server-first.md)).

## Date

2026-12-18

## Context

The owner develops on Linux and has no Mac. ios-dl downloads and runs
updated yt-dlp and gallery-dl code at runtime, which App Review guideline
2.5.2 forbids. Downloader apps have also been rejected under guideline 5.2.3
(Palladium's updates, <https://docs.getpalladium.app/app-store-patches>).

## Decision

- Build the app on GitHub Actions macOS runners with `xcodebuild` and code
  signing turned off, and package an unsigned `.ipa`.
- The owner signs and installs it with a sideload provider of their choice.
- Minimum iOS version: 26, for the Liquid Glass design.

## Alternatives rejected

- **App Store or TestFlight.** Blocked by guidelines 2.5.2 and 5.2.3.
- **Signing in CI with an Apple developer certificate.** Not needed while
  the owner's sideload provider signs the app.

## Consequences

- Entitlements depend on what the sideload provider keeps when it re-signs:
  background modes, Live Activities and App Groups must be tested with it
  before a feature relies on them.
- A share extension needs App Groups or a shared Keychain to read the logins;
  these may break when the provider changes the Team ID.
