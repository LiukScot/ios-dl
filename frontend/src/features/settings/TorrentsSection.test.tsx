import { act } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { torrents } from '../../test/download';
import { render, serve, settle, type } from '../../test/render';
import { TorrentsSection } from './TorrentsSection';

const field = (name: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${name}"]`)!;
const enter = async (name: string, text: string) => {
  type(field(name), text);
  act(() => void field(name).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })));
  await settle();
};
const show = async () => {
  const { settings } = torrents();
  const routes: Parameters<typeof serve>[0] = { 'GET /api/torrents': { body: torrents() }, 'PUT /api/torrents/settings': { body: settings } };
  const fetch = serve(routes);
  await render(<TorrentsSection />);
  await settle();
  const saved = () => fetch.mock.calls.filter(([, init]) => init?.method === 'PUT').map(([, init]) => JSON.parse(init!.body as string));
  return { routes, saved, settings };
};

describe('TorrentsSection', () => {
  it('saves a speed in bytes and an empty field as no limit, keeping the rest', async () => {
    const { saved, settings } = await show();
    await enter('Upload limit', '1,5');
    await enter('Stop seeding at ratio', '');
    expect(saved()).toEqual([
      { ...settings, upload_limit: 1_500_000 },
      { ...settings, ratio: null }
    ]);
  });

  it('keeps both of two changes made before the first is saved', async () => {
    const { saved, settings } = await show();
    act(() => document.querySelector<HTMLInputElement>('[role="switch"]')!.click());
    await enter('Stop seeding after', '3');
    expect(saved().at(-1)).toEqual({ ...settings, ask_without_vpn: false, days: 3 });
  });

  describe('with a server that answers late', () => {
    const pause = () => act(async () => new Promise((resolve) => setTimeout(resolve, 5)));
    const slow = async () => {
      let state = torrents();
      const saved: unknown[] = [];
      const waiting: (() => void)[] = [];
      vi.stubGlobal('fetch', async (_: string, init?: RequestInit) => {
        const put = init?.method === 'PUT';
        if (put) {
          state = { ...state, settings: JSON.parse(init.body as string) };
          saved.push(state.settings);
        }
        const answer = new Response(JSON.stringify(put ? state.settings : state));
        if (saved.length > 0) await new Promise<void>((resolve) => waiting.push(resolve));
        return answer;
      });
      await render(<TorrentsSection />);
      await pause();
      return {
        saved,
        set: async (name: string, text: string) => {
          type(field(name), text);
          act(() => void field(name).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })));
          await pause();
        },
        /** Lets the oldest request that waits have its answer. */
        answer: async () => {
          waiting.shift()?.();
          await pause();
        }
      };
    };
    const all = { ...torrents().settings, ratio: 3, days: 4, upload_limit: 1_000_000 };

    it('keeps a change made while the list is read again', async () => {
      const { saved, set, answer } = await slow();
      await set('Stop seeding at ratio', '3');
      await answer();
      await set('Stop seeding after', '4');
      await answer();
      await set('Upload limit', '1');
      for (let n = 0; n < 4; n++) await answer();
      expect(saved.at(-1)).toEqual(all);
    });

    it('keeps a change that waits for the save before it', async () => {
      const { saved, set, answer } = await slow();
      await set('Stop seeding at ratio', '3');
      await set('Stop seeding after', '4');
      await answer();
      await answer();
      await set('Upload limit', '1');
      for (let n = 0; n < 4; n++) await answer();
      expect(saved.at(-1)).toEqual(all);
    });
  });

  it('refuses what is not a number, and shows the refusal of the server', async () => {
    const { routes, saved } = await show();
    await enter('Stop seeding after', 'a week');
    expect(document.querySelector('[role="alert"]')!.textContent).toContain('“a week” is not a number');
    expect(saved()).toEqual([]);
    routes['PUT /api/torrents/settings'] = { status: 422, body: { error: 'A limit is out of range.' } };
    await enter('Download limit', '0.01');
    expect([...document.querySelectorAll('[role="alert"]')].at(-1)!.textContent).toBe('A limit is out of range.');
    // The value in use is read again after the refusal.
    await vi.waitFor(async () => {
      await settle();
      expect(field('Download limit').value).toBe('');
    });
  });
});
