# Torrents

one-dl downloads magnet links and `.torrent` files with `librqbit` 9.1.0, a
library inside the server ([ADR 0005](../adr/0005-built-in-torrent-engine.md)).
The code is in `server/src/torrents/`.

## Adding one

| Added as | What happens |
| --- | --- |
| `.torrent` file (up to 10 MB) | The file holds the list of files, so the user chooses and confirms in one panel. |
| Magnet link | The list comes from the people who share the torrent. Without a VPN the user confirms first, because asking them already shows the server's address. Then the user chooses the files. |

A torrent already in the list is refused before one-dl asks anyone about it.

Files go straight into the download folder. A name already taken gets a number,
and nothing there is overwritten. A download still in the list keeps its names
also after its files were moved away: removing it deletes by name, which must not
reach another download's files. The library creates every file of a torrent,
also those not chosen, because pieces cross file borders; one-dl deletes them
when the torrent is done.

Three torrents download at once, apart from the links, whose number is in
Settings. A torrent that only seeds takes no place; one that nobody shares keeps
its place until it is paused or removed.

## VPN

| `ONE_DL_VPN_INTERFACE` | State on the page | What torrents do |
| --- | --- | --- |
| Not set (default) | Off | They use the server's own address, each after the user confirms. Settings can turn the question off. |
| Set, for example `wg0`, and up | On | They connect only through that interface. |
| Set, and down or missing | Off | They wait, and go on when it is back. |

If the setting is removed, the torrents added without a confirmation stop. Once
it is back, Retry and Seed again start them through the VPN, and no confirmation
is stored for the next time.

one-dl binds its torrent connections to the interface, so a VPN that drops stops
them at once. It must be visible inside the container: run one-dl in the VPN
container's network (`network_mode: "service:<vpn>"`), or bring the interface up
in its own. Two limits:

- The names of trackers are looked up with the container's DNS, which can be
  outside the VPN. The VPN container's network avoids it.
- Only torrents are bound. yt-dlp and gallery-dl use the container's normal route.

## Port

`ONE_DL_TORRENT_PORT` (default 4240, TCP) receives connections from other
people's programs. Torrents work without it, with fewer peers. To open it,
publish it on the container (`-p 4240:4240`) and forward it on the router or at
the VPN provider. Settings says whether someone has connected from outside since
the server started; one-dl asks no external service to check it. Peers are also
looked for through the DHT, which sends UDP from a random port.

## Seeding

A finished torrent uploads to others until the first of these:

| Reason shown | When |
| --- | --- |
| Ratio reached | Uploaded ÷ size reaches the limit, 2.0 by default. |
| Time reached | It has seeded for 7 days, by default. Time with the server or the VPN off does not count. |
| Stopped by you | The user pressed Stop seeding. |
| Files moved or deleted | It reads the original files, so moving or renaming one ends it. |
| No VPN was set up | It was added with a VPN that the container no longer has. |
| An error | For example a full disk or a file that cannot be read. Seed again retries. |

Settings changes or turns off both limits. One torrent can seed with no limit,
or with its own ratio, which replaces both limits. After a limit is raised,
Seed again continues the torrents the lower one stopped.

## Limits of speed

Download and upload limits are set in Settings for all torrents together and
apply at once. The lowest is 0.1 MB/s: the library fails with less than one
16 KiB block per second, and the margin keeps it usable.

## What is stored

The database decides which torrents run. `torrents` holds the `.torrent` data,
the chosen files, the consent to go without a VPN, the uploaded total and the
seeding time; `torrent_settings` holds the one row of settings. The library's
uploaded count restarts from zero at every start, so one-dl saves the total every
30 seconds and when a torrent closes.

`<data>/torrents/` keeps which pieces each torrent has, so a restart does not
read the files again. one-dl deletes the library's `session.json` before it
starts the library, which would otherwise reopen by itself torrents that must
not connect. The library is closed while there is nothing to download or seed.

## Not included

Scheduled speed limits, stopping idle torrents, a limit on how many seed at
once, blocklists, a watched folder, a VPN port that changes while one-dl runs,
and encrypted peer connections, which `librqbit` does not offer.
