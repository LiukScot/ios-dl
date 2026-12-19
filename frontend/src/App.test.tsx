import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { App } from './App';
import { navigate } from './lib/navigation';
import { download } from './test/download';
import { button, render, serve, settle } from './test/render';

const main = () => document.querySelector('main')!;

describe('App', () => {
  it('shows the first page at once and lets a page the navbar opens rise in', async () => {
    serve({ 'GET /api/downloads': { body: [download()] }, 'GET /api/cookies': { body: [] } });
    await render(<App />);
    await settle();
    expect(main().classList.contains('dl-page-in')).toBe(false);
    act(() => navigate('/settings'));
    expect(main().classList.contains('dl-page-in')).toBe(true);
  });

  it('opens the add panel with the link of a history entry', async () => {
    const entry = { id: 1, url: 'https://ex.ample/v', site: 'ex.ample', title: 'Lake', kind: 'video', size: 1, finished_at: 1, download_id: null };
    serve({ 'GET /api/downloads': { body: [] }, 'GET /api/history?search=': { body: { entries: [entry], more: false } } });
    await render(<App />);
    act(() => document.querySelector<HTMLElement>('nav a[href="/history"]')!.click());
    await settle();
    expect(document.querySelector('[aria-current="page"]')!.textContent).toBe('History');
    act(() => document.querySelector<HTMLElement>('[aria-label="Show details"]')!.click());
    act(() => button('Download again').click());
    expect(document.querySelector<HTMLTextAreaElement>('#add-url')!.value).toBe('https://ex.ample/v');
  });
});
