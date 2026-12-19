# yt-dlp runtime

How the one-dl server runs yt-dlp and gallery-dl, keeps them up to date, and
turns their results into files. Status: built
([roadmap](roadmap.md), phase 1, steps 1 and 3). The code is in `server/src/` (`routing.rs` chooses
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
7. **Failures.** The server sorts an error by its text: a login, the format,
   private or removed content, a blocked country, too many requests, no
   network, a full disk. The page has a sentence for each that says what to do.
   Any other error shows its last line. "Unsupported URL" from yt-dlp retries
   the link with gallery-dl.
8. **Log of a failure.** The error output of the last failed attempt, at most
   its last 64 KB, stays in the database until the download is retried or
   removed. Before it is saved, every link becomes `[link]` and every cookie
   value of 6 characters or more that the program received becomes `[cookie]`.
   The short error line under the download comes from this cleaned text.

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

## Playlists and many links

`server/src/playlist.rs` lists a playlist or a channel with `yt-dlp
--flat-playlist`, which reads the titles without opening each video: a channel
of 300 videos takes about 6 seconds, and after 60 the server gives up. The tabs
of a YouTube channel become one list. At most 500 videos are listed, and at
most 500 links join the queue at once.

The page decides from the address whether to ask for the list
(`frontend/src/features/downloads/links.ts`), because asking for every link would
add those seconds to each one:

- A YouTube playlist or channel, or an address with `/playlist/`, `/sets/`,
  `/album/` or `/showcase/`: the panel shows the videos to pick. When yt-dlp
  finds no list there, the link downloads as usual.
- A YouTube video with `list=`: the video downloads alone, and a row offers the
  playlist.
- Any other link downloads as one entry. A playlist of a site the page does not
  know becomes one entry with many files.

Some YouTube Music links put `VL` before the playlist's id (`list=VLPL…`).
yt-dlp adds that prefix by itself and YouTube refuses it twice, so
`routing::parse_link` removes it from every link.

Each picked video is a download of its own, with the title from the list until
yt-dlp says the real one. Links pasted together are added in one transaction:
all, or none when one is not a web link. The page refuses a playlist or a
channel among them, because it would download whole without asking.

## What goes in the file

yt-dlp writes title, author, date, chapters and the cover in every file
(`--embed-metadata`, `--embed-thumbnail`). A video in its original format gets
no cover: to hold one, yt-dlp turns a WebM into an MKV. A file that cannot hold
its tags is kept without them: the server runs yt-dlp again on the file already
downloaded, first without the cover, then without any tag.

## Choices for a link

The add panel sends choices from a fixed list with the link. They are stored
with the download, so a retry uses the same ones, and the server proposes those
of the last link for the next, on every device (`GET /api/choices`). A link sent
without choices takes the last ones. `server/src/choices.rs` is the only code
that turns them into yt-dlp arguments. Torrents and gallery-dl ignore them.

| Choice | What it does |
| --- | --- |
| Quality, at most | Takes the largest video up to the limit. When the site has only larger ones it takes the smallest of them. The shorter side counts, so a vertical 1080x1920 video is 1080p. |
| Original | The best the site has, unchanged. |
| MP4 for iPhone (default) | Prefers H.264 and AAC, in an MP4. YouTube has H.264 only up to 1080p, so 4K needs Original. A site without H.264 gives what it has. |
| MKV | The original video and audio in an MKV file. |
| Audio only | The audio track, or the sound of the video on a site that has no separate one. Original and M4A keep the site's audio when it already has that format; a conversion to MP3 is about 190 kbit/s. |
| Subtitles | English and Italian ones written by the author, inside the video. Automatic ones are left out. A subtitle the site does not send does not stop the video. |

- Nothing is re-encoded except audio: converting a video would keep the server's
  processor busy for longer than the download.
- MP4 changes the container of MKV and FLV files only. A WebM stays as it is: its
  old codecs do not fit in an MP4, and an iPhone would not play them there.
- A song stays a song, also when the choice is a video format.
- A file that changes container keeps its own subtitles as text. Subtitles that
  are pictures, as on a Blu-ray, do not fit in an MP4.
- A file that cannot be converted fails with the kind `format`, and the page says
  to choose other options. yt-dlp gives the same message when the disk is full,
  so the server checks the free space first and then says that.
- When a run with subtitles fails, the server runs yt-dlp once more without them.
  The video already downloaded is reused.

## Updates of yt-dlp and gallery-dl

`server/src/tools.rs` updates both programs. Settings shows the versions in
use, the last check, the reason of a failed update and a button to check now
(`GET /api/tools`, `POST /api/tools/check`).

- The server checks at start and then every 24 hours. When PyPI does not
  answer it tries again after one hour, because the network may not be up yet
  when the container starts.
- pip does the work. `pip install --dry-run --report` names the newest stable
  release, its SHA-256 and what it requires. The release is then installed with
  `--require-hashes`, as a wheel, without dependencies: those come from the
  image.
- yt-dlp pins one exact `yt-dlp-ejs` version, the scripts that solve YouTube's
  challenges, so the two are installed together.
- Each version has its own folder, `<data>/tools/<program>/<version>`. A release
  is installed in `new` and takes its final name only after `--version` answers
  with the expected number.
- A run uses the folder through `PYTHONPATH`, which Python reads before the
  packages of the image. A running download finishes with the version it
  started with, so the previous folder stays until the next update or restart.
- At start the server uses the newest version that runs, from the folders and
  the image, and deletes the other folders. A newer image therefore wins over
  an older update, and the image is the fallback.
- A failed update changes nothing and is shown as `unreachable`, `checksum`,
  `install` or `broken`.
- The time of the last check is not stored: every start checks again.
- The yt-dlp and gallery-dl versions are separate from the one-dl version.
  Dependabot still proposes new pins for the image.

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
