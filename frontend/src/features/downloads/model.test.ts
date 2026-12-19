import { describe, expect, it } from 'vitest';

import { choices, download as item, torrent, torrents } from '../../test/download';
import { choicesLine, detail, fileKind, group, percent, title, typedNumber, vpnRule } from './model';

const noon = new Date('2026-12-18T12:00:00');
const at = (iso: string) => new Date(iso).getTime() / 1000;

describe('group', () => {
  it('queues active, then waiting, then newest ready, and sums only running speeds', () => {
    const groups = group(
      [
        item({ id: 'q', status: 'queued' }),
        item({ id: 'r', status: 'running', speed: 100 }),
        item({ id: 'p', status: 'paused', speed: 50 }),
        item({ id: 'f', status: 'failed' }),
        item({ id: 'old', status: 'done', finished_at: at('2026-12-17T23:00:00') }),
        item({ id: 'new', status: 'done', finished_at: at('2026-12-18T09:00:00'), torrent: torrent({ upload_speed: 7 }) })
      ]
    );
    expect(groups.queue.map((d) => d.id)).toEqual(['r', 'p', 'q', 'new', 'old']);
    expect(groups.attention.map((d) => d.id)).toEqual(['f']);
    expect(groups.down).toBe(100);
    expect(groups.up).toBe(7);
  });
});

describe('title and percent', () => {
  it('falls back to the link without scheme and www', () => {
    expect(title(item({}))).toBe('youtube.com/watch?v=x');
    expect(title(item({ title: 'Lake' }))).toBe('Lake');
  });

  it('is unknown without a total and never passes 100', () => {
    expect(percent(item({ received: 5 }))).toBeNull();
    expect(percent(item({ received: 41, total: 100 }))).toBe(41);
    expect(percent(item({ received: 120, total: 100 }))).toBe(100);
  });
});

describe('detail', () => {
  it('shows bytes, speed and time left while running', () => {
    const text = detail(item({ status: 'running', received: 1_200_000_000, total: 2_900_000_000, speed: 6_400_000, eta: 240 }));
    expect(text).toBe('youtube.com · 1.2 GB of 2.9 GB · 6.4 MB/s · 4 min left');
  });

  it('counts files for a gallery and says when it is starting', () => {
    expect(detail(item({ status: 'running', site: 'reddit.com', files_done: 7 }))).toBe('reddit.com · 7 files');
    expect(detail(item({ status: 'running', files_done: 1 }))).toBe('youtube.com · 1 file');
    expect(detail(item({ status: 'running' }))).toBe('youtube.com · starting');
  });

  it('explains a login failure and shows other errors as they are', () => {
    expect(detail(item({ status: 'failed', error_kind: 'login', error: 'raw' }))).toContain('cookie');
    expect(detail(item({ status: 'failed', error_kind: 'format', error: 'raw' }))).toContain('other options');
    expect(detail(item({ status: 'failed', error_kind: 'other', error: 'HTTP Error 500' }))).toBe('HTTP Error 500');
  });

  it('names the site of a queued or paused download', () => {
    expect(detail(item({ status: 'queued' }))).toBe('Queued · youtube.com');
    expect(detail(item({ status: 'paused' }))).toBe('youtube.com · paused');
    expect(detail(item({ status: 'running', received: 5_000 }))).toBe('youtube.com · 5 kB');
  });

  it('sums the files of a finished download', () => {
    const done = item({ status: 'done', files: [{ path: 'a', size: 1_000_000 }, { path: 'b', size: 2_000_000 }] });
    expect(detail(done)).toBe('youtube.com · 2 files · 3 MB');
  });

  it('shows the time a download finished today and the date of an older one', () => {
    const today = item({ status: 'done', finished_at: at('2026-12-18T08:34:00') });
    const older = item({ status: 'done', finished_at: at('2026-12-10T08:34:00') });
    expect(detail(today, noon)).toMatch(/08:34( AM)?$/);
    expect(detail(older, noon)).toMatch(/Dec 10, 2026$/);
  });
});

describe('a torrent', () => {
  const seeding = { status: 'done' as const, files: [{ path: 'a', size: 3_400_000_000 }] };

  it('says how far it is and who it is getting it from', () => {
    const running = { status: 'running', received: 38, total: 100 } as const;
    expect(detail(item({ ...running, speed: 9_200_000, torrent: torrent({ peers: 24 }) }))).toBe('Torrent · 38% · 9.2 MB/s · 24 peers');
    expect(detail(item({ ...running, torrent: torrent() }))).toBe('Torrent · 38% · looking for peers');
    expect(detail(item({ ...running, torrent: torrent({ activity: 'waiting_for_vpn' }) }))).toBe('Torrent · waiting for the VPN');
  });

  it('says what it gives back, then why it stopped', () => {
    expect(detail(item({ ...seeding, torrent: torrent({ upload_speed: 1_100_000, ratio: 0.84 }) }))).toBe('Seeding · 1.1 MB/s up · ratio 0.84');
    expect(detail(item({ ...seeding, torrent: torrent({ activity: 'checking' }) }))).toBe('Seeding · checking files');
    expect(detail(item({ ...seeding, torrent: torrent({ stopped: 'ratio', ratio: 2.01 }) }))).toBe('Torrent · 3.4 GB · seeding stopped: ratio 2.01 reached');
    // The limit that applies now is not the one that stopped it.
    expect(detail(item({ ...seeding, torrent: torrent({ stopped: 'ratio', ratio: 2, ratio_limit: 5 }) }))).toContain('ratio 2.0 reached');
  });

  it('names itself a torrent, never shows an empty site, in the other states', () => {
    expect(detail(item({ site: '', torrent: torrent() }))).toBe('Queued · Torrent');
    expect(detail(item({ site: '', status: 'paused', torrent: torrent() }))).toBe('Torrent · paused');
    expect(detail(item({ status: 'failed', error_kind: 'vpn', torrent: torrent() }))).toContain('no VPN was set up');
    expect(detail(item({ status: 'failed', error_kind: 'other', error: 'Disk full', torrent: torrent() }))).toBe('Disk full');
  });
});

describe('vpnRule', () => {
  it('says what torrents do in each state', () => {
    const { settings } = torrents();
    expect(vpnRule(torrents())).toBe('Torrents ask first');
    expect(vpnRule(torrents({ settings: { ...settings, ask_without_vpn: false } }))).toBe('Torrents start anyway');
    expect(vpnRule(torrents({ vpn: 'on' }))).toBe('Torrents use it');
    expect(vpnRule(torrents({ vpn: 'off' }))).toBe('Torrents wait for it');
  });
});

describe('choicesLine', () => {
  it('leaves out what the other medium ignores', () => {
    expect(choicesLine(choices())).toBe('Video · Best · MP4 for iPhone');
    expect(choicesLine(choices({ quality: '720p', video_format: 'mkv', subtitles: true }))).toBe('Video · 720p · MKV · Subtitles');
    expect(choicesLine(choices({ media: 'audio', subtitles: true }))).toBe('Audio only · M4A');
  });
});

describe('typedNumber', () => {
  it('reads a comma or a point, empty as no limit, and refuses the rest', () => {
    expect(['1,5', ' 2.0 ', '', '-1', '1.2.3', 'two', '1e9'].map(typedNumber)).toEqual([1.5, 2, null, undefined, undefined, undefined, undefined]);
  });
});

describe('fileKind', () => {
  it('follows the extension', () => {
    expect(['a/Film.MKV', 'b.flac', 'c.jpeg', 'd.zip', 'mp4'].map(fileKind)).toEqual(['video', 'audio', 'image', 'other', 'other']);
  });
});
