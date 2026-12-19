import type { Choices, Download, Torrent, Torrents } from '../lib/api';

/** A download as the server sends it, queued with no progress; `patch` changes any field. */
export const download = (patch: Partial<Download> = {}): Download => ({
  id: 'a',
  url: 'https://www.youtube.com/watch?v=x',
  site: 'youtube.com',
  engine: 'yt-dlp',
  status: 'queued',
  title: null,
  kind: null,
  received: 0,
  total: null,
  files_done: 0,
  speed: 0,
  eta: null,
  error_kind: null,
  error: null,
  has_log: false,
  created_at: 0,
  finished_at: null,
  files: [],
  torrent: null,
  ...patch
});

/** What the server proposes before the user has chosen anything. */
export const choices = (patch: Partial<Choices> = {}): Choices => ({
  media: 'video',
  quality: 'best',
  video_format: 'mp4',
  audio_format: 'm4a',
  subtitles: false,
  ...patch
});

/** What a torrent has besides its download: seeding with the usual limits. */
export const torrent = (patch: Partial<Torrent> = {}): Torrent => ({
  activity: 'active',
  peers: 0,
  upload_speed: 0,
  uploaded: 0,
  ratio: 0,
  seeding_seconds: 0,
  limit: 'settings',
  ratio_limit: 2,
  seconds_limit: 7 * 24 * 60 * 60,
  stopped: null,
  ...patch
});

/** The torrent state of a server with no VPN and the first settings. */
export const torrents = (patch: Partial<Torrents> = {}): Torrents => ({
  vpn: 'unset',
  port: 4240,
  reachable: false,
  settings: { ask_without_vpn: true, ratio: 2, days: 7, download_limit: null, upload_limit: null },
  ...patch
});
