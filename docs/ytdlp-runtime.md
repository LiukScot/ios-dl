# yt-dlp runtime

How the one-dl server runs yt-dlp and gallery-dl, keeps them up to date, and
turns their results into files. Status: planned for phase 1, step 1
([roadmap](roadmap.md)). The on-device design for the iOS app (phase 2) is in
[ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md) and in this file's
Git history.

## Architecture

1. **Image.** The Docker image ships Python, yt-dlp, gallery-dl, ffmpeg and
   Deno. yt-dlp needs a JavaScript runtime to solve YouTube's challenges and
   ffmpeg to merge separate video and audio tracks.
2. **Processes.** The Rust server starts yt-dlp or gallery-dl as a child
   process for each download, with arguments it builds itself, and reads
   progress from their output. Cancelling a download stops the process.
3. **Cookies.** For a site with a stored login, the server writes a temporary
   Netscape cookie file readable only by the process, passes it with
   `--cookies`, and deletes it when the process ends, on success, failure or
   cancel.
4. **Files.** Each download writes into a temporary folder and moves the
   finished files into the download folder, so a half-written file never
   looks finished.

## Routing

One function chooses the engine for a link; every path calls it
(`AGENTS.md` §2).

| Link | Engine |
| --- | --- |
| Magnet link or `.torrent` file | Torrent engine ([ADR 0005](../adr/0005-built-in-torrent-engine.md)) |
| Reddit image, GIF or gallery (`i.redd.it`, `preview.redd.it`, gallery posts) | gallery-dl |
| Reddit video (`v.redd.it`) | yt-dlp |
| Any other link | yt-dlp, then gallery-dl when yt-dlp finds no video |

Site notes: [docs/sites/reddit.md](sites/reddit.md).

## Updates of yt-dlp and gallery-dl

- Once a day the server asks PyPI for a newer release.
- It downloads the wheel and installs it into a new folder under the data
  volume, with pip's `--require-hashes` and the SHA-256 PyPI publishes. A
  mismatch keeps the current version and shows a message in the interface.
- It runs a smoke test (import and version) before switching, and keeps the
  last version that worked for rollback.
- The versions baked into the image are the fallback when the data volume has
  none.
- The yt-dlp and gallery-dl versions are separate from the one-dl version.

## Security

- A link from the interface or the API reaches yt-dlp and gallery-dl only as a
  URL argument after `--`. Nothing from outside sets their options. YTDLnis
  1.8.4 and earlier let a website pass yt-dlp arguments, which ran code
  ([SonarSource](https://www.sonarsource.com/blog/ytdlnis-argument-injection-rce/)).
- Cookies live in the database and in short-lived files readable only by the
  process. They are never logged.

## Open risks

1. Download speed and progress parsing differ between yt-dlp and gallery-dl
   output; the progress bar may need per-engine parsing.
2. Licences: gallery-dl is GPL-2.0-only and is called as a separate program,
   not linked. The one-dl licence is not decided yet.
