# Reddit

How Reddit serves media, and what one-dl must do to save it. Findings were
verified on 2026-12-18 with `curl` and yt-dlp 2026.12.12 against a public
GIF post.

## What blocks a download

| Request | Without login | With the `reddit_session` cookie |
| --- | --- | --- |
| `https://www.reddit.com/<post>/.json` | `403`, HTML page titled "Blocked" | `200 application/json` |
| `https://i.redd.it/<id>.gif` with `Accept: text/html…` (what a browser sends) | `307` to `https://www.reddit.com/media?url=…`, a page that plays the GIF as a video with no download option | same |
| `https://i.redd.it/<id>.gif` with `Accept: image/*` | `200 image/gif`, the real file | same |

- The connection must look like a browser's. On 2026-12-19, from one address
  and with the same valid cookie and headers, Python's `urllib` and
  `curl_cffi` got the JSON, and yt-dlp's and gallery-dl's default connections
  got the `403` "Blocked" page. yt-dlp then says `Your IP address is unable to
  access the Reddit API`, also when the address is fine.
- The `reddit_session` cookie alone is enough for the JSON API. Other
  cookies are not needed. Tested with an iPhone Safari user agent.
- The media host (`i.redd.it`) needs no cookie. It only needs an `Accept`
  header that asks for an image.

## What yt-dlp does

- yt-dlp's Reddit extractor reads the post JSON. It treats the session as
  logged in only when the `reddit_session` cookie is present. Without it,
  a blocked JSON request ends with `Account authentication is required`.
- For video posts (`v.redd.it`) it extracts the formats itself.
- For image and GIF posts it hands the `i.redd.it` URL to the generic
  extractor, which follows the browser redirect to `reddit.com/media?url=…`
  and fails with `Unsupported URL`. yt-dlp does not save images.

## What one-dl does

- Every link of `reddit.com` and `redd.it`: yt-dlp runs with
  `--impersonate chrome` and gallery-dl with `--option browser=chrome`. Other
  sites keep the default connection, because yt-dlp warns that impersonation
  can slow downloads down.
- Post links: read the post JSON with the stored `reddit_session` cookie. When
  Reddit still refuses, the cookie is missing or has expired, and the page asks
  for it.
- Image, GIF and gallery posts: gallery-dl, whose Reddit extractor covers
  `i.redd.it`, `preview.redd.it` and galleries (`gallery_data`,
  `media_metadata`). Media requests send `Accept: image/*`.
- Video posts: yt-dlp.
- Share links from the Reddit app (`/r/<sub>/s/<id>`) are short links:
  follow the redirect first, then drop the query string (`?share_id=…`).

## Desktop notes

On Linux, yt-dlp could not read the Reddit login from Chrome because the
`secretstorage` module was missing (`failed to decrypt cookie`). With
`uv tool install yt-dlp --with secretstorage` and
`--cookies-from-browser chrome` the login works. one-dl does not read
browser cookies: the user uploads a `cookies.txt` exported from the browser
in Settings.

Checked on 2026-12-18 in the one-dl image: `https://i.redd.it/<id>.jpeg`
downloads with gallery-dl without cookies.
