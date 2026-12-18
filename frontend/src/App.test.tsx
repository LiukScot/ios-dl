import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { App } from './App';
import { navigate } from './lib/navigation';
import { download } from './test/download';
import { render, serve, settle } from './test/render';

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
});
