# yt-dlp runtime

How ios-dl runs yt-dlp and gallery-dl on an iPhone, keeps them up to date,
and turns their results into saved files. Status: proposed; nothing is built
yet. The research behind it, with sources:
[docs/research/ytdlp-on-ios.md](research/ytdlp-on-ios.md).

## Why Python

yt-dlp and gallery-dl are Python programs: yt-dlp alone has about 1,800
site extractors. There is no Swift port, and one would have to follow the
sites' changes every day. The app therefore embeds a Python interpreter and
calls them ([ADR 0002](../adr/0002-embedded-python-ytdlp-gallery-dl.md)).

## Architecture

1. **Interpreter.** CPython (3.13 or later, official iOS support from
   PEP 730) as an XCFramework built from BeeWare's Python-Apple-support on
   the GitHub Actions macOS runner. Swift calls it through a small C bridge.
   Binary extension modules are packaged as frameworks, as the Python iOS
   guide requires.
2. **Extraction.** Swift passes a URL to yt-dlp or gallery-dl and receives
   the metadata: title, formats, media URLs, the headers and cookies the
   media requests need.
3. **Transfer.** Swift downloads the bytes with a background `URLSession`,
   because iOS suspends Python when the app leaves the foreground.
4. **Merging.** Separate video and audio tracks are merged with
   AVFoundation (`AVMutableComposition`, passthrough export, re-encode as
   fallback). ffmpeg is not shipped at first.
5. **YouTube challenges.** The `yt-dlp-apple-webkit-jsi` plugin solves the
   JavaScript challenges with Apple's WebKit, because yt-dlp cannot launch
   Deno, Node or QuickJS as a process on iOS.
6. **Saving.** PhotoKit for Photos, the app's container for Files.

## Routing

| Link | Engine |
| --- | --- |
| Reddit image, GIF or gallery (`i.redd.it`, `preview.redd.it`, gallery posts) | gallery-dl |
| Reddit video (`v.redd.it`) | yt-dlp |
| Any other site | yt-dlp, then gallery-dl when yt-dlp finds no video |

Site notes: [docs/sites/reddit.md](sites/reddit.md).

## Updates of yt-dlp and gallery-dl

- The app checks PyPI (or the GitHub release) for a newer version.
- It downloads the wheel into `Application Support/runtime/<package>/<version>/`.
- It verifies the SHA-256 against `SHA2-256SUMS` (GitHub) or the PyPI digest,
  and refuses the update when the check fails.
- It runs a smoke test (import, version, one extraction) before switching,
  and keeps the last version that worked for rollback.
- `yt-dlp-ejs` is pinned to the exact version the installed yt-dlp requires.
- `yt-dlp -U` does not work for this layout and is not used.
- The yt-dlp and gallery-dl versions are separate from the app version.

## Security

- External input (share sheet, Shortcuts, clipboard, URL schemes) passes only
  a URL. It never sets yt-dlp or gallery-dl options. YTDLnis 1.8.4 and
  earlier let a website pass a `COMMAND` extra into yt-dlp arguments, which
  ran code in the app ([SonarSource](https://www.sonarsource.com/blog/ytdlnis-argument-injection-rce/)).
- Cookies live in the Keychain and are never logged.

## Open risks

Each one is checked on a real iPhone, signed by the owner's sideload
provider, before the design depends on it.

1. Python imports packages from a writable folder at runtime.
2. `yt-dlp-apple-webkit-jsi` solves YouTube challenges on device. Without it
   some YouTube formats are missing.
3. AVFoundation merges the codecs real sites serve (H.264, VP9, AV1 with AAC
   or Opus). Passthrough export has known failures.
4. The sideload provider keeps the entitlements the app needs: background
   modes, Live Activities, App Groups (for a share extension).
5. Background `URLSession` transfers can be delayed by hours.
6. C extensions (`pycryptodomex`, `curl_cffi`, `brotli`) build for iOS, or
   the features that need them are disabled with a visible message.
7. Licences: gallery-dl is GPL-2.0-only; a GPL ffmpeg build would make the
   app GPL. The app licence is not decided yet.
