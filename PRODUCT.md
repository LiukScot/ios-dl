# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

A self-hosted server with a web interface, run as one Docker container and
opened from a browser on the same private network (a LAN or a Tailscale
tailnet). An iOS app is phase 2 ([roadmap](docs/roadmap.md),
[ADR 0004](adr/0004-server-first.md)).

## Users

The owner, and people like them, who run a home server and save media from the
web: videos, audio, images and GIFs from Reddit, YouTube, X, Instagram, TikTok
and the other sites yt-dlp and gallery-dl support, plus torrents. Today they use
Palladium on the phone, yt-dlp in a terminal and a separate torrent client, and
hit sites those tools cannot save (for example a Reddit GIF that plays as a
video and offers no download).

Open: other audiences were not named yet.

## Product Purpose

one-dl downloads anything a link points to, from one page: a video or gallery
link goes to yt-dlp or gallery-dl, a magnet or `.torrent` file to the built-in
torrent engine. Downloads run on the server, so they continue when the phone or
laptop is closed. Success is never having to look for another tool to save
something.

## Positioning

- One queue for every kind of link: videos, galleries and torrents.
- Handles the cases yt-dlp alone gets wrong, starting with Reddit GIFs
  ([docs/sites/reddit.md](docs/sites/reddit.md)).
- Keeps up with the sites by itself: it updates yt-dlp and gallery-dl without a
  new image ([runtime](docs/ytdlp-runtime.md)).
- Shows its state on the Homepage dashboard (gethomepage.dev) with a widget.
- Every feature of the best downloader apps, in one place
  ([feature inventory](docs/feature-inventory.md)).

## Operating Context

- The user pastes a link from a phone or a laptop, then leaves; downloads can
  take hours.
- The server is reachable only from the private network. The first version has
  no login: network access is the protection, as for the other services on the
  owner's server.
- Finished files stay in a folder on the server and can be downloaded from the
  browser.

## Capabilities and Constraints

- Sites: what yt-dlp supports, plus images, GIFs and galleries through
  gallery-dl. Torrents through magnet links and `.torrent` files.
- Logins are kept as cookies per site on the server and never leave it except
  to the site they belong to. They never appear in logs.
- External input passes only a URL or a torrent, plus choices from a fixed
  list the server defines, such as audio only or at most 1080p. The server
  turns each choice into arguments itself. Free text never becomes a yt-dlp
  or gallery-dl option or argument; the URL goes after `--`.
- Not in phase 1: the iOS app, user accounts, access from the internet, debrid
  services.

## Brand Commitments

- Name: one-dl, in the family of yt-dlp and gallery-dl.
- Look: the design system of GoonCave (Material 3, near-black page, neutral
  surfaces, one accent colour), copied as tokens and base components
  ([ADR 0006](adr/0006-gooncave-design-tokens.md)).
- Open: voice and tone were not decided yet.

## Evidence on Hand

- Research on other downloader apps: [docs/research/downloader-apps.md](docs/research/downloader-apps.md).
- Research on running yt-dlp on iOS, for phase 2: [docs/research/ytdlp-on-ios.md](docs/research/ytdlp-on-ios.md).
- No screenshots, users or press exist yet. Do not invent them.

## Product Principles

1. Paste a link and leave: the server finishes the job.
2. The site's best quality by default; every choice is available but never required.
3. The user's logins and downloads stay on their own server.
4. When something cannot be saved, say what, why, and what the user can do.
