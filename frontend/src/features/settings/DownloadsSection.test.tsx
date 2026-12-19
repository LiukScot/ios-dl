import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { render, serve, settle } from '../../test/render';
import { DownloadsSection } from './DownloadsSection';

const radio = (count: number) => [...document.querySelectorAll<HTMLInputElement>('[name="parallel"]')].find((input) => input.parentElement!.textContent === `${count}`)!;

describe('DownloadsSection', () => {
  it('shows how many links download at once and saves another number', async () => {
    const routes: Parameters<typeof serve>[0] = { 'GET /api/settings': { body: { parallel: 2 } }, 'PUT /api/settings': { body: { parallel: 4 } } };
    const fetch = serve(routes);
    await render(<DownloadsSection />);
    await settle();
    expect(radio(2).checked).toBe(true);
    routes['GET /api/settings'] = { body: { parallel: 4 } };
    act(() => radio(4).click());
    await settle();
    expect(radio(4).checked).toBe(true);
    expect(fetch).toHaveBeenCalledWith('/api/settings', expect.objectContaining({ method: 'PUT', body: '{"parallel":4}' }));
  });

  it('goes back to the number in use when the server refuses', async () => {
    serve({ 'GET /api/settings': { body: { parallel: 2 } }, 'PUT /api/settings': { status: 422, body: { error: 'Too many.' } } });
    await render(<DownloadsSection />);
    await settle();
    act(() => radio(5).click());
    await settle();
    expect(radio(2).checked).toBe(true);
    expect(document.querySelector('[role="alert"]')!.textContent).toBe('Too many.');
  });
});
