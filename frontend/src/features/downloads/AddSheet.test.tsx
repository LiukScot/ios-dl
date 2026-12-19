import { act } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { choices, download, torrents } from '../../test/download';
import { button, render, serve, settle, type } from '../../test/render';
import { AddSheet } from './AddSheet';

const backdrop = () => document.querySelector<HTMLElement>('.dl-sheet-backdrop')!;
const press = (target: Element) => target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
const click = (target: Element) => target.dispatchEvent(new MouseEvent('click', { bubbles: true }));

describe('AddSheet', () => {
  it('leaves the focus where the user put it when the page re-renders', async () => {
    const sheet = await render(<AddSheet onClose={() => {}} />);
    const cancel = button('Cancel');
    cancel.focus();
    // The page passes a new onClose on every poll.
    await sheet.rerender(<AddSheet onClose={() => {}} />);
    expect(document.activeElement).toBe(cancel);
  });

  it('stays open when a selection dragged out of the panel ends on the backdrop', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => {
      press(document.querySelector('#add-url')!);
      click(backdrop());
    });
    expect(backdrop().dataset.closing).toBeUndefined();
  });

  it('closes on a tap outside the panel', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => {
      press(backdrop());
      click(backdrop());
    });
    expect(backdrop().dataset.closing).toBe('true');
  });

  it('sends the link, then unmounts once the panel has slid away', async () => {
    const fetch = serve({ 'POST /api/downloads': { body: download() }, 'GET /api/downloads': { body: [] } });
    const onClose = vi.fn();
    await render(<AddSheet onClose={onClose} />);
    type(document.querySelector('#add-url')!, 'https://ex.ample/v');
    act(() => document.querySelector('form')!.requestSubmit());
    await settle();
    expect(fetch).toHaveBeenCalledWith('/api/downloads', expect.objectContaining({ body: JSON.stringify({ url: 'https://ex.ample/v' }) }));
    expect(backdrop().dataset.closing).toBe('true');
    expect(onClose).not.toHaveBeenCalled();
    act(() => document.querySelector('form')!.dispatchEvent(new AnimationEvent('animationend', { animationName: 'dl-sheet-out', bubbles: true })));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it('closes on Escape', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
    expect(backdrop().dataset.closing).toBe('true');
  });

  it('rises above the keyboard of a phone, not for a page zoomed with two fingers', async () => {
    const viewport = Object.assign(new EventTarget(), { height: 844, offsetTop: 0, scale: 1 });
    vi.stubGlobal('visualViewport', viewport);
    vi.spyOn(document.documentElement, 'clientHeight', 'get').mockReturnValue(844);
    await render(<AddSheet onClose={() => {}} />);
    const inset = () => backdrop().style.getPropertyValue('--keyboard-inset');
    const change = (now: Partial<typeof viewport>) => act(() => void Object.assign(viewport, now).dispatchEvent(new Event('resize')));
    expect(inset()).toBe('');
    change({ height: 508 });
    expect(inset()).toBe('336px');
    change({ offsetTop: 100 });
    expect(inset()).toBe('236px');
    change({ height: 422, offsetTop: 0, scale: 2 });
    expect(inset()).toBe('');
  });

  describe('the choices', () => {
    const row = () => document.querySelector<HTMLButtonElement>('.dl-choices');
    const option = (text: string) => [...document.querySelectorAll('.dl-choice label')].find((label) => label.textContent === text)!.querySelector('input')!;
    const choose = (text: string) => act(() => option(text).click());
    const groups = () => [...document.querySelectorAll('.dl-choice legend')].map((legend) => legend.textContent);
    const routes = { 'GET /api/choices': { body: choices() }, 'POST /api/downloads': { body: download() }, 'GET /api/downloads': { body: [] } };
    const sent = (fetch: ReturnType<typeof serve>) => JSON.parse(fetch.mock.calls.find(([, init]) => init?.method === 'POST')![1]!.body as string);
    const submit = async () => {
      type(document.querySelector('#add-url')!, 'https://ex.ample/v');
      act(() => document.querySelector('form')!.requestSubmit());
      await settle();
    };

    it('shows the last ones in a row, changes them and sends them with the link', async () => {
      const fetch = serve(routes);
      await render(<AddSheet onClose={vi.fn()} />);
      await settle();
      expect(row()!.textContent).toBe('Video · Best · MP4 for iPhoneSame as last time');
      expect(groups()).toEqual([]);
      act(() => row()!.click());
      expect(document.activeElement).toBe(document.body);
      expect(groups()).toEqual(['Download', 'Quality, at most', 'Format']);
      choose('720p');
      act(() => document.querySelector<HTMLInputElement>('[role="switch"]')!.click());
      expect(row()!.textContent).toBe('Video · 720p · MP4 for iPhone · SubtitlesAlso for the next links');
      choose('Audio only');
      expect(groups()).toEqual(['Download', 'Format']);
      choose('MP3');
      await submit();
      expect(sent(fetch)).toEqual({
        url: 'https://ex.ample/v',
        choices: choices({ media: 'audio', quality: '720p', audio_format: 'mp3', subtitles: true })
      });
    });

    it('still sends the link when the server does not say the last ones', async () => {
      const fetch = serve({ ...routes, 'GET /api/choices': { status: 500, body: { error: 'No database.' } } });
      await render(<AddSheet onClose={vi.fn()} />);
      await settle();
      expect(row()!.disabled).toBe(true);
      expect(row()!.textContent).toContain('No database.');
      await submit();
      expect(sent(fetch)).toEqual({ url: 'https://ex.ample/v' });
    });

    it('are not offered for a magnet, which ignores them', async () => {
      serve(routes);
      await render(<AddSheet onClose={vi.fn()} />);
      await settle();
      type(document.querySelector('#add-url')!, 'magnet:?xt=urn:btih:abc');
      expect(row()).toBeNull();
    });
  });

  describe('with a torrent', () => {
    const draft = {
      hash: 'h',
      name: 'Spring',
      files: [
        { index: 0, path: 'Spring.mkv', size: 1_900_000_000 },
        { index: 1, path: 'Extras.mp4', size: 640_000_000 }
      ]
    };
    const magnet = 'magnet:?xt=urn:btih:abc';
    const refused = { status: 428, body: { error: 'Confirm to go on.' } };
    const sent = (fetch: ReturnType<typeof serve>, path: string) =>
      fetch.mock.calls.filter(([url, init]) => url === path && init?.method === 'POST').map(([, init]) => JSON.parse(init!.body as string));
    // happy-dom accepts only http and ftp in a URL field, browsers any scheme: the event skips its check.
    const submit = async () => {
      act(() => void document.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })));
      await settle();
    };

    it('asks before a magnet connects without a VPN, then downloads only the chosen files', async () => {
      const routes: Parameters<typeof serve>[0] = {
        'GET /api/torrents': { body: torrents() },
        'GET /api/downloads': { body: [] },
        'POST /api/torrents/magnet': refused,
        'POST /api/torrents': { status: 201, body: download() }
      };
      const fetch = serve(routes);
      await render(<AddSheet onClose={vi.fn()} />);
      type(document.querySelector('#add-url')!, magnet);
      await submit();
      expect(document.querySelector('[role="alert"]')!.textContent).toContain('The VPN is off.');
      routes['POST /api/torrents/magnet'] = { body: draft };
      expect(button('Continue without VPN').type).toBe('submit');
      await submit();
      expect(sent(fetch, '/api/torrents/magnet').map((body) => body.without_vpn)).toEqual([false, true]);

      // The consent is not asked twice.
      expect(document.querySelector('[role="alert"]')).toBeNull();
      expect(button('Download').textContent).toBe('Download · 2.5 GB');
      const switches = [...document.querySelectorAll<HTMLInputElement>('[role="switch"]')];
      act(() => switches[2].click());
      expect(switches[0].checked).toBe(false);
      expect(button('Download').textContent).toBe('Download · 1.9 GB');
      await submit();
      expect(sent(fetch, '/api/torrents')).toEqual([{ hash: 'h', files: [0], without_vpn: true }]);
      expect(backdrop().dataset.closing).toBe('true');
    });

    it('asks again when the magnet changes after the question', async () => {
      const fetch = serve({ 'POST /api/torrents/magnet': refused });
      await render(<AddSheet onClose={vi.fn()} />);
      type(document.querySelector('#add-url')!, magnet);
      await submit();
      type(document.querySelector('#add-url')!, `${magnet}d`);
      expect(document.querySelector('[role="alert"]')).toBeNull();
      await submit();
      expect(sent(fetch, '/api/torrents/magnet').map((body) => body.without_vpn)).toEqual([false, false]);
    });

    it('reads a dropped file and shows the warning with its files', async () => {
      const fetch = serve({ 'GET /api/torrents': { body: torrents() }, 'POST /api/torrents/file': { body: draft } });
      await render(<AddSheet onClose={vi.fn()} />);
      const file = new File(['d4:infoe'], 'spring.torrent');
      const drop = new Event('drop', { bubbles: true, cancelable: true });
      Object.assign(drop, { dataTransfer: { files: [file], types: ['Files'] } });
      act(() => void document.querySelector('.dl-sheet')!.dispatchEvent(drop));
      await settle();
      // The files come first, then the panel that shows them asks for the VPN state.
      await settle();
      expect(fetch).toHaveBeenCalledWith('/api/torrents/file', expect.objectContaining({ body: file }));
      expect(document.querySelector('[role="alert"]')!.textContent).toContain('The VPN is off.');
      expect(button('Download without VPN').disabled).toBe(false);
      act(() => document.querySelector<HTMLInputElement>('[role="switch"]')!.click());
      expect(button('Download without VPN').disabled).toBe(true);
    });

    it('leaves a dragged link to the browser, which writes it in the field', async () => {
      await render(<AddSheet onClose={vi.fn()} />);
      const drop = new Event('drop', { bubbles: true, cancelable: true });
      Object.assign(drop, { dataTransfer: { files: [], types: ['text/uri-list', 'text/plain'] } });
      act(() => void document.querySelector('#add-url')!.dispatchEvent(drop));
      expect(drop.defaultPrevented).toBe(false);
    });

    it('stops looking for the magnet when the panel goes away', async () => {
      let signal: AbortSignal | null | undefined;
      vi.stubGlobal('fetch', (_: string, init: RequestInit) => {
        signal = init.signal;
        return new Promise(() => {});
      });
      const sheet = await render(<AddSheet onClose={vi.fn()} />);
      type(document.querySelector('#add-url')!, magnet);
      act(() => void document.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })));
      // The request never answers, so settle() would wait for it forever.
      await vi.waitFor(async () => {
        await act(async () => {});
        expect(document.querySelector('[role="status"]')!.textContent).toContain('list of files');
      });
      await sheet.rerender(null);
      expect(signal!.aborted).toBe(true);
    });
  });
});
