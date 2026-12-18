# yt-dlp runtime

How the one-dl server runs yt-dlp and gallery-dl, keeps them up to date, and
turns their results into files. Status: built in phase 1, step 1, except automatic updates
([roadmap](roadmap.md)). The code is in `server/src/` (`routing.rs` chooses
the engine, `engine.rs` builds the command lines and reads the output,
`queue.rs` runs them). The on-device design for the iOS app (phase 2) is in
[ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md) and in this file's
Git history.

## Architecture

1. **Image.** The Docker image ships Python, yt-dlp, gallery-dl, ffmpeg and
   Deno. yt-dlp needs a JavaScript runtime to solve YouTube's challenges,
   ffmpeg to merge separate video and audio tracks, and `curl_cffi` to
   impersonate a browser on sites that require it. `docker/requirements.txt`
   pins every Python package with its SHA-256; regenerate it with
   `uv pip compile docker/requirements.in --generate-hashes --python-version 3.13 -o docker/requirements.txt`.
2. **Processes.** The Rust server starts yt-dlp or gallery-dl as a child
   process for each download, with arguments it builds itself, and reads
   progress from their output. Cancelling a download stops the process.
3. **Cookies.** The user uploads a Netscape `cookies.txt` in Settings. The
   server splits it by site (the domain without its leading dot and `www.`)
   and stores each site's lines in the database; a new file replaces the
   sites it names and keeps the others. For a download it writes every stored
   line to a file readable only by the server user, passes it with
   `--cookies`, and deletes it when the process ends, on success, failure or
   cancel. yt-dlp and gallery-dl send each cookie only to its own domain, so
   a short link (`youtu.be`) gets the cookies of the site it leads to. At
   start the server deletes cookie files a killed server left behind.
   Settings shows how many sites have cookies and finds one by name.
4. **Files.** Each download writes into `<data>/work/<id>` and moves the
   finished files into the download folder, adding ` (2)` to a name that is
   taken, so a half-written file never looks finished. A pause keeps the
   partial files, so yt-dlp resumes them. yt-dlp's thumbnail is kept apart in
   `<data>/thumbnails`; an image download is its own thumbnail.
5. **Progress.** yt-dlp prints a progress line (`--progress-template`) and the
   title and codecs before the transfer (`--print before_dl:`). `--print`
   makes yt-dlp quiet, so `--progress` turns the progress lines back on. gallery-dl
   prints each saved file. The server writes progress to the database at most
   once a second; the page reads it every second while something runs.
6. **Stop.** Each run is its own process group: pause and remove kill
   yt-dlp and the ffmpeg or deno processes it started. tini, the image's
   first process, reaps them. A resumed download waits until its paused run
   has ended. The server reads all of a program's error output and keeps the
   last 64 KB.
7. **Failures.** The last error line is shown to the user. An error that
   asks for a login becomes "add the cookie"; "Unsupported URL" from yt-dlp
   retries the link with gallery-dl.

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

Status: not built. Until then Dependabot proposes new pins daily and a new
image ships them. The plan:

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
