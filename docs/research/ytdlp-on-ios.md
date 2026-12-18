# Running yt-dlp on iOS

Web research done on 2026-12-18. Items marked **unverified** were not
confirmed in a primary source. The resulting design is in
[docs/ytdlp-runtime.md](../ytdlp-runtime.md).

## 1. Embedding CPython

- CPython supports iOS officially since 3.13 (PEP 730, Tier 3). python.org
  ships no iOS binary: an XCFramework is built or taken from BeeWare's
  Python-Apple-support (branches 3.13 to 3.16, arm64 device, arm64/x86_64
  simulator). Sources: <https://peps.python.org/pep-0730/>,
  <https://docs.python.org/3/using/ios.html>,
  <https://github.com/beeware/Python-Apple-support>.
- Python runs only embedded, through the C API: an XCFramework, a
  "Process Python libraries" build phase, and an init that sets
  `PyConfig.home`.
- Each binary module (`.so`) goes into its own framework with a `.fwork`
  marker; Python's `AppleFrameworkLoader` loads it.
- Importing pure-Python packages from a writable folder at runtime is not
  forbidden by the docs. **Unverified** on device.
- PythonKit (<https://github.com/pvieito/PythonKit>) is documented for
  macOS/Linux; its use with the iOS XCFramework is **unverified**. A small
  C bridge is the safer default.

## 2. Updating yt-dlp at runtime

- yt-dlp has no required dependencies (`dependencies = []`). Its `default`
  extra skips brotli on iOS (`sys_platform != 'ios'`). Source:
  <https://github.com/yt-dlp/yt-dlp/blob/master/pyproject.toml>.
- `yt-dlp -U` refuses to update a pip-style install. The app must update by
  itself and verify `SHA2-256SUMS`. Source: `yt_dlp/update.py`.
- `yt-dlp-ejs` "MUST match" the version yt-dlp pins. Source:
  <https://github.com/yt-dlp/yt-dlp/wiki/EJS>.
- Re-importing yt-dlp in the same process after an update is fragile; the
  official updater restarts the process. **Unverified** on iOS.
- Optional C extensions and what is lost without them:
  `pycryptodomex` (AES-128 HLS), `brotli` (Brotli responses),
  `curl_cffi` (browser impersonation, used in a Reddit fallback path).
  Behaviour without them is **unverified**.

## 3. ffmpeg and subprocesses

- ffmpeg-kit was archived on 2026-07-02; its successor FFmpegKitNext ships
  source only. Source: <https://github.com/arthenica/ffmpeg-kit>.
- yt-dlp calls ffmpeg as a separate program. iOS apps cannot launch
  processes; a-Shell runs its ffmpeg as WebAssembly ("no sockets, no forks").
  Source: <https://github.com/holzschu/a-shell>.
- Options: pick pre-merged formats; merge with AVFoundation (passthrough has
  reported codec failures:
  <https://developer.apple.com/forums/thread/122384>); or build ffmpeg as
  an in-process library later.
- Embedding chapters, subtitles, thumbnails, remuxing and audio extraction
  also need ffmpeg or an AVFoundation replacement.

## 4. JavaScript for YouTube

- yt-dlp needs a JavaScript runtime (Deno, Node, QuickJS, Bun) plus
  `yt-dlp-ejs` for YouTube. All are separate programs, so none can run on
  iOS. Source: <https://github.com/yt-dlp/yt-dlp/wiki/EJS>.
- The `yt-dlp-apple-webkit-jsi` plugin solves the challenges with Apple's
  WebKit and "should work" on iOS 14+ with yt-dlp 2025.11.12 or later. It is
  maintained by a yt-dlp maintainer. Source:
  <https://github.com/grqz/yt-dlp-apple-webkit-jsi>. **Unverified** on device.
- Without a solver some YouTube formats are missing and HLS fragments can
  fail with 403 (<https://github.com/yt-dlp/yt-dlp/issues/15556>).

## 5. Existing projects

- **Palladium** (<https://github.com/tfourj/Palladium>, GPL-3.0, Swift and
  Python, v1.5.2 on 2026-12-08): yt-dlp, gallery-dl, ffmpeg and PythonKit on
  device, with a package manager. See [ADR 0001](../../adr/0001-build-from-scratch.md).
- **kewlbear/YoutubeDL** (MIT, last push 2023-07-30): yt-dlp with embedded
  FFmpeg and PythonKit; "NOT AppStore-safe".
- **a-Shell**: embeds Python through `ios_system`, ffmpeg as WebAssembly.
- **SW-DLT** (<https://github.com/net00-1/SW-DLT>): a Shortcut front end for
  yt-dlp and gallery-dl that runs inside a-Shell.

## 6. iOS limits for a downloader

- Python sockets stop when the app is suspended. Long transfers need a
  background `URLSession`
  (<https://developer.apple.com/documentation/foundation/downloading-files-in-the-background>).
- Background transfers are effectively discretionary and can wait hours
  (<https://developer.apple.com/forums/thread/751757>).
- `BGContinuedProcessingTask` (iOS 26) shows system progress for work the
  user starts; forum reports describe tasks ending early
  (<https://developer.apple.com/forums/thread/801126>).
- Live Activities can run up to 8 hours; iOS 26 has reported bugs
  (<https://developer.apple.com/forums/thread/797676>). **Unverified** for
  updates from the background in a sideloaded app.
- App Review guideline 2.5.2 forbids downloading executable code, so runtime
  updates of yt-dlp rule out the App Store and TestFlight.

## 7. Reddit images

- yt-dlp's Reddit extractor handles video only; image posts go to the
  generic extractor. Verified locally, see [Reddit](../sites/reddit.md).
- gallery-dl (GPL-2.0-only, pure Python, depends only on `requests`)
  extracts `i.redd.it`, `preview.redd.it` and galleries, and reads the same
  Netscape `cookies.txt` as yt-dlp. Sources:
  <https://github.com/mikf/gallery-dl/blob/master/gallery_dl/extractor/reddit.py>,
  <https://pypi.org/project/gallery-dl/>.
