# Home screen

The Download tab: the queue, readable at a glance, with a field to add a link.
Style: the iOS standard, at the level of Apple's Files, Music and Podcasts
([PRODUCT.md](../PRODUCT.md)).

## What it shows

- **In progress:** downloads that are running or paused. Each row has a
  progress bar, the size received of the total, the time left, and a
  pause or resume button.
- **Queued:** downloads waiting, in the order they were added. A download
  that a site blocked until the user signs in stays here and says so
  ("Instagram asks you to sign in.").
- **Saved today:** downloads finished today, with the time they finished.
- An empty section is hidden. With no downloads at all, the screen says
  "Nothing to download" and how to start.

Every row shows a symbol for the kind (video, audio, GIF, image), the
title, the site, and the size when known. A pasted link shows a link symbol
and no kind until the site reports what it points to.

## Adding a link

The field above the tab bar takes one http or https link
(`DownloadLink.parse`). Spaces around the link are ignored; text with spaces
inside, other schemes and text without a host are refused. The Get button
stays disabled until the link is valid, and the line above the field says
"A link starts with https://" while the text is not one. A link only ever
becomes a URL in the queue: it never sets downloader options.

A new link goes after every existing row, so rows already on screen do not
move. Until the site reports a title, the row shows host, path and query
(`youtube.com/watch?v=abc`) and the site name (`YouTube` for youtube.com,
youtu.be and their subdomains).

At the accessibility text sizes the Get button moves under the field.
Dragging the list lowers the keyboard, following the finger.

## Vibration

Every tap answers with the same short, firm vibration
(`SensoryFeedback.tap`: a solid impact at 0.7 intensity): Get or the
keyboard's Go when the link is added, pause and resume, and switching tabs.
A link the bar refuses vibrates with the system error pattern instead, so it
can be told apart without looking. Scrolling and typing do not vibrate, and
iOS skips every vibration when System Haptics is off.

## Not built yet

- No download happens: the queue starts with sample items
  (`SampleQueue`), and a pasted link stays queued.
- Signing in to a site, and the Library, History and Settings tabs. Those
  three tabs say they are not available in this test build.
