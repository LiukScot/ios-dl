import { describe, expect, it } from 'vitest';

import { download as item } from '../../test/download';
import { detail, group, percent, title } from './model';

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
        item({ id: 'new', status: 'done', finished_at: at('2026-12-18T09:00:00') })
      ],
      noon
    );
    expect(groups.queue.map((d) => d.id)).toEqual(['r', 'p', 'q', 'new', 'old']);
    expect(groups.attention.map((d) => d.id)).toEqual(['f']);
    expect(groups.running).toBe(1);
    expect(groups.queued).toBe(1);
    expect(groups.speed).toBe(100);
    expect(groups.readyToday).toBe(1);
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
