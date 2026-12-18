import type { Download } from '../lib/api';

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
  created_at: 0,
  finished_at: null,
  files: [],
  ...patch
});
