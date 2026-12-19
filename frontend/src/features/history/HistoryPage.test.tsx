import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { HistoryEntry } from '../../lib/api';
import { download } from '../../test/download';
import { answer, button, question, render, serve, settle, type } from '../../test/render';
import { HistoryPage } from './HistoryPage';

const entry = (id: number, patch: Partial<HistoryEntry> = {}): HistoryEntry => ({
  id,
  url: `https://ex.ample/${id}`,
  site: 'ex.ample',
  title: `Video ${id}`,
  kind: 'video',
  size: 1_000_000,
  finished_at: 1,
  download_id: null,
  ...patch
});
const page = (entries: HistoryEntry[], more = false) => ({ body: { entries, more } });
const titles = () => [...document.querySelectorAll('.dl-title')].map((title) => title.textContent);
const open = (position: number) => act(() => document.querySelectorAll<HTMLButtonElement>('[aria-label="Show details"]')[position]!.click());

afterEach(() => vi.useRealTimers());

describe('HistoryPage', () => {
  it('adds older entries under those already shown', async () => {
    serve({
      'GET /api/history?search=': page([entry(3), entry(2)], true),
      'GET /api/history?search=&before=2': page([entry(1)])
    });
    await render(<HistoryPage onAgain={() => {}} />);
    await settle();
    expect(titles()).toEqual(['Video 3', 'Video 2']);
    act(() => button('Show more').click());
    await settle();
    expect(titles()).toEqual(['Video 3', 'Video 2', 'Video 1']);
    expect(() => button('Show more')).toThrow();
  });

  it('downloads an entry again, and opens only a web link', async () => {
    const magnet = 'magnet:?xt=urn:btih:aa';
    serve({ 'GET /api/history?search=': page([entry(2), entry(1, { url: magnet, kind: 'torrent', site: '' })]) });
    const onAgain = vi.fn();
    await render(<HistoryPage onAgain={onAgain} />);
    await settle();
    open(1);
    expect(document.querySelector('a')).toBeNull();
    act(() => button('Download again').click());
    expect(onAgain).toHaveBeenCalledWith(magnet);
    open(0);
    expect(document.querySelector('a')!.getAttribute('href')).toBe('https://ex.ample/2');
  });

  it('opens the files of an entry only while the server has them', async () => {
    const saved = download({ id: 'd', status: 'done', title: 'Video 2', files: [{ path: 'v.mp4', size: 1 }] });
    serve({
      'GET /api/downloads': { body: [saved] },
      'GET /api/history?search=': page([entry(2, { download_id: 'd' }), entry(1)])
    });
    await render(<HistoryPage onAgain={() => {}} />);
    await settle();
    expect([...document.querySelectorAll('button.dl-thumb')].map((thumb) => thumb.getAttribute('aria-label'))).toEqual(['Open “Video 2”']);
  });

  it('deletes one entry at once and all of them after a question', async () => {
    const fetch = serve({
      'GET /api/history?search=': page([entry(1)]),
      'DELETE /api/history/1': { body: null },
      'DELETE /api/history': { body: null }
    });
    const deleted = () => fetch.mock.calls.filter(([, init]) => init?.method === 'DELETE').map(([path]) => path);
    await render(<HistoryPage onAgain={() => {}} />);
    await settle();
    open(0);
    act(() => button('Delete from the history').click());
    await settle();
    expect(deleted()).toEqual(['/api/history/1']);
    act(() => button('Delete all').click());
    expect(question()).toContain('whole history');
    await answer(false);
    expect(deleted()).toHaveLength(1);
    act(() => button('Delete all').click());
    await answer(true);
    expect(deleted()[1]).toBe('/api/history');
  });

  it('searches once the typing stops, and says when nothing matches', async () => {
    const fetch = serve({ 'GET /api/history?search=': page([entry(1)]), 'GET /api/history?search=lake+%25': page([]) });
    await render(<HistoryPage onAgain={() => {}} />);
    await settle();
    const field = document.querySelector<HTMLInputElement>('input')!;
    type(field, 'lak');
    type(field, 'lake % ');
    await vi.waitFor(() => expect(fetch).toHaveBeenCalledWith('/api/history?search=lake+%25', expect.anything()));
    await settle();
    expect(document.querySelector('.dl-empty')!.textContent).toBe('Nothing in the history matches “lake %”.');
    expect(fetch.mock.calls.filter(([path]) => path.includes('search=lak'))).toHaveLength(1);
    expect(document.querySelector('input')).toBe(field);
  });
});
