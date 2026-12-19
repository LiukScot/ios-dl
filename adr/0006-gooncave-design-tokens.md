# ADR 0006: Copy GoonCave's design tokens and base components

## Status

Accepted

## Date

2026-12-18

## Context

The owner wants one-dl to use GoonCave's design system: Material 3, a
near-black page, neutral surfaces and one accent colour
(`gooncave/docs/styles.md`). In GoonCave it is about 6,800 lines:
`frontend/src/index.css` (tokens), `frontend/src/app.css` (components, mostly
gallery screens), `lib/accents.ts`, `lib/appearanceTheme.ts` and
`stores/appearanceStore.ts`.

## Decision

Copy only the tokens and the base components one-dl uses (buttons, option
groups, lists, form fields, switches, panels), about 500 lines, into one-dl's
frontend. The file header names the GoonCave commit it was copied from.

## Alternatives rejected

- **Copy everything once.** Brings thousands of lines of gallery styles one-dl
  never uses.
- **A shared package installed from GoonCave's repository.** Stays aligned,
  but every style change in one-dl would need a GoonCave release first.

## Consequences

- A fix to a base component in GoonCave is not applied to one-dl by itself.
  When the copied files change in GoonCave, port the change by hand; the header
  commit shows what one-dl has.

## Exception: the video player

The viewer is GoonCave's, but videos and sound use the browser's own controls
(decided by the owner on 2026-12-19). On an iPhone the browser the owner uses
showed its controls over ours, although the page never asks for them.

- **Rejected: GoonCave's player everywhere.** Hiding the browser's controls
  depends on what each browser does.
- **Rejected: the browser's player on iPhones only.** Two players to maintain
  and a device to detect.
- **Cost.** The player looks different in each browser, and a double tap on a
  side of a video no longer skips 10 seconds.
