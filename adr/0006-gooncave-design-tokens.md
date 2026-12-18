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
