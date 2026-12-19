import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { answer, render, serve, settle } from '../../test/render';
import { SettingsPage } from './SettingsPage';

const sites = ['accounts.google.com', 'ads.google.com', 'google.com', 'reddit.com'].map((domain) => ({ domain, updated_at: 1 }));

describe('SettingsPage', () => {
  it('opens on the site a failed download needs and removes only that one', async () => {
    const fetch = serve({ 'GET /api/cookies': { body: sites }, 'DELETE /api/cookies/reddit.com': { status: 204, body: null } });
    await render(<SettingsPage site="old.reddit.com" />);
    await settle();
    const rows = [...document.querySelectorAll('.dl-search li .dl-title')].map((row) => row.textContent);
    expect(rows).toEqual(['reddit.com']);
    act(() => document.querySelector<HTMLButtonElement>('button[aria-label="Remove the cookies of reddit.com"]')!.click());
    await settle();
    expect(fetch).toHaveBeenCalledWith('/api/cookies/reddit.com', expect.objectContaining({ method: 'DELETE' }));
  });

  it('deletes every cookie only after the user confirms', async () => {
    const fetch = serve({ 'GET /api/cookies': { body: sites }, 'DELETE /api/cookies': { status: 204, body: null } });
    await render(<SettingsPage site={null} />);
    await settle();
    expect(document.querySelector('.dl-title')!.textContent).toBe('4 sites');
    const deleteAll = [...document.querySelectorAll('button')].find((button) => button.textContent === 'Delete all')!;
    act(() => deleteAll.click());
    await answer(false);
    expect(fetch).not.toHaveBeenCalledWith('/api/cookies', expect.objectContaining({ method: 'DELETE' }));
    act(() => deleteAll.click());
    await answer(true);
    expect(fetch).toHaveBeenCalledWith('/api/cookies', expect.objectContaining({ method: 'DELETE' }));
  });
});
