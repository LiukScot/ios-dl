# ADR 0005: Built-in torrent engine

## Status

Accepted

## Date

2026-12-18

## Context

one-dl downloads torrents from magnet links and `.torrent` files. The owner's
server already runs qBittorrent with its own interface.

## Decision

Embed `librqbit`, a Rust torrent library, in the one-dl server. Torrents share
the one-dl queue, cookies-free download folder and Homepage widget.

## Alternatives rejected

- **Control qBittorrent through its Web API.** No second torrent client on the
  owner's server, but anyone who installs one-dl must also install and
  configure qBittorrent, and the queue state lives in two programs.
- **Start the `transmission` or `aria2` daemon inside the container.** A second
  process to supervise and a second API to translate.

## Consequences

- one-dl needs a TCP peer port open on the host to be reached from outside.
- On the owner's server qBittorrent can be removed once one-dl covers its use.
  one-dl listens on 4240, not on qBittorrent's 6881, so both can run.
