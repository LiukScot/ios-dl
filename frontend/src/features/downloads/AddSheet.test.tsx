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
    const fetch = serve({ 'POST /api/downloads/batch': { body: { added: 1 } }, 'GET /api/downloads': { body: [] } });
    const onClose = vi.fn();
    await render(<AddSheet onClose={onClose} />);
    type(document.querySelector('#add-url')!, 'https://ex.ample/v');
    act(() => document.querySelector('form')!.requestSubmit());
    await settle();
    expect(fetch).toHaveBeenCalledWith('/api/downloads/batch', expect.objectContaining({ body: JSON.stringify({ links: [{ url: 'https://ex.ample/v' }], incognito: false }) }));
    expect(backdrop().dataset.closing).toBe('true');
    expect(onClose).not.toHaveBeenCalled();
    act(() => document.querySelector('form')!.dispatchEvent(new AnimationEvent('animationend', { animationName: 'dl-sheet-out', bubbles: true })));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it('opens with a link of the history and keeps it out of it on request, once', async () => {
    const fetch = serve({ 'POST /api/downloads/batch': { body: { added: 1 } }, 'GET /api/downloads': { body: [] } });
    await render(<AddSheet link="https://ex.ample/v" onClose={() => {}} />);
    const incognito = document.querySelector<HTMLInputElement>('[name="incognito"]')!;
    expect(incognito.checked).toBe(false);
    act(() => incognito.click());
    act(() => document.querySelector('form')!.requestSubmit());
    await settle();
    expect(fetch).toHaveBeenCalledWith(
      '/api/downloads/batch',
      expect.objectContaining({ body: JSON.stringify({ links: [{ url: 'https://ex.ample/v' }], incognito: true }) })
    );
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

  describe('several links', () => {
    const field = () => document.querySelector<HTMLTextAreaElement>('#add-url')!;
    const submit = async () => {
      act(() => document.querySelector('form')!.requestSubmit());
      await settle();
    };
    const posts = (fetch: ReturnType<typeof serve>) =>
      fetch.mock.calls.filter(([, init]) => init?.method === 'POST').map(([path, init]) => [path, JSON.parse(init!.body as string)]);
    const alert = () => document.querySelector('[role="alert"]')?.textContent;
    const entry = (n: number) => ({ url: `https://ex.ample/${n}`, title: `Video ${n}`, duration: 120 });
    const routes = () => ({
      'GET /api/choices': { body: choices() },
      'GET /api/downloads': { body: [] },
      'POST /api/downloads/batch': { body: { added: 2 } },
      'POST /api/playlist': { body: { title: 'Lakes', entries: [entry(1), entry(2), entry(3)], more: true } }
    });

    it('adds every pasted line once, with the same choices', async () => {
      const fetch = serve(routes());
      await render(<AddSheet onClose={() => {}} />);
      await settle();
      type(field(), ' https://ex.ample/1\r\n\nhttps://ex.ample/2\nhttps://ex.ample/1\n');
      expect(button('Download 2 links').type).toBe('submit');
      await submit();
      expect(posts(fetch)).toEqual([
        ['/api/downloads/batch', { links: [{ url: 'https://ex.ample/1' }, { url: 'https://ex.ample/2' }], choices: choices(), incognito: false }]
      ]);
      expect(backdrop().dataset.closing).toBe('true');
    });

    it('names the line that is not a link and adds nothing', async () => {
      const fetch = serve(routes());
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/1\nmilk and eggs');
      await submit();
      expect(alert()).toContain('“milk and eggs” is not a web link');
      type(field(), 'https://ex.ample/1\nmagnet:?xt=a');
      expect(alert()).toBeUndefined();
      await submit();
      expect(alert()).toContain('magnet');
      type(field(), 'https://ex.ample/1\nhttps://www.youtube.com/@lakes');
      await submit();
      expect(alert()).toContain('channel on its own: “https://www.youtube.com/@lakes”');
      type(field(), 'ex.ample/1');
      await submit();
      expect(alert()).toContain('“ex.ample/1” is not a web link');
      type(field(), Array.from({ length: 501 }, (_, n) => `https://ex.ample/${n}`).join('\n'));
      await submit();
      expect(alert()).toContain('500');
      expect(posts(fetch)).toEqual([]);
    });

    it('sends on Enter and starts a line on Shift+Enter', async () => {
      const fetch = serve(routes());
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/1');
      const enter = (shiftKey: boolean) => act(() => void field().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', shiftKey, bubbles: true, cancelable: true })));
      enter(true);
      await settle();
      expect(posts(fetch)).toEqual([]);
      enter(false);
      await settle();
      expect(posts(fetch)).toHaveLength(1);
    });

    it('starts a line on Enter with a touch keyboard, which has no Shift+Enter', async () => {
      const fetch = serve(routes());
      const real = window.matchMedia.bind(window);
      vi.spyOn(window, 'matchMedia').mockImplementation((query) => (query === '(pointer: coarse)' ? Object.assign(new EventTarget(), { matches: true }) as MediaQueryList : real(query)));
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/1');
      const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
      act(() => void field().dispatchEvent(enter));
      await settle();
      expect(enter.defaultPrevented).toBe(false);
      expect(posts(fetch)).toEqual([]);
    });

    it('shows the videos of a playlist and adds the chosen ones', async () => {
      const fetch = serve(routes());
      await render(<AddSheet onClose={() => {}} />);
      await settle();
      type(field(), 'https://www.youtube.com/playlist?list=PL1');
      expect(button('Show the videos').type).toBe('submit');
      await submit();
      expect(document.querySelector('h2')!.textContent).toBe('Lakes');
      expect(document.body.textContent).toContain('its first 3 videos');
      const switches = [...document.querySelectorAll<HTMLInputElement>('[role="switch"]')];
      act(() => switches[2]!.click());
      expect(button('Download · 2 videos').type).toBe('submit');
      await submit();
      const link = ({ url, title }: ReturnType<typeof entry>) => ({ url, title });
      expect(posts(fetch)).toEqual([
        ['/api/playlist', { url: 'https://www.youtube.com/playlist?list=PL1' }],
        ['/api/downloads/batch', { links: [link(entry(1)), link(entry(3))], choices: choices(), incognito: false }]
      ]);
    });

    it('downloads one video of a playlist, and offers the others', async () => {
      const fetch = serve(routes());
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://www.youtube.com/watch?v=a&list=PL1');
      act(() => button('Choose from the playlist').click());
      await settle();
      expect(posts(fetch)[0]![0]).toBe('/api/playlist');
      expect(document.querySelector('h2')!.textContent).toBe('Lakes');
    });

    it('downloads a link that only looked like a playlist', async () => {
      const fetch = serve({ ...routes(), 'POST /api/playlist': { body: { title: null, entries: [], more: false } } });
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/albums/1');
      await submit();
      await settle();
      expect(posts(fetch).map(([path]) => path)).toEqual(['/api/playlist', '/api/downloads/batch']);
      expect(backdrop().dataset.closing).toBe('true');
    });

    it('adds nothing when the user cancels while the list is read', async () => {
      const fetch = serve({ ...routes(), 'POST /api/playlist': { body: { title: null, entries: [], more: false } } });
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/albums/1');
      act(() => document.querySelector('form')!.requestSubmit());
      act(() => button('Cancel').click());
      await settle();
      expect(posts(fetch).map(([path]) => path)).toEqual(['/api/playlist']);
    });

    it('forgets a failed download before it shows the playlist', async () => {
      serve({ ...routes(), 'POST /api/downloads/batch': { status: 500, body: { error: 'No database.' } } });
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://www.youtube.com/watch?v=a&list=PL1');
      await submit();
      expect(alert()).toBe('No database.');
      act(() => button('Choose from the playlist').click());
      await settle();
      expect(document.querySelector('h2')!.textContent).toBe('Lakes');
      expect(alert()).toBeUndefined();
    });

    it('still takes a dropped torrent after a link that was not a playlist', async () => {
      const fetch = serve({
        ...routes(),
        'POST /api/playlist': { body: { title: null, entries: [], more: false } },
        'POST /api/downloads/batch': { status: 500, body: { error: 'No database.' } }
      });
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://ex.ample/albums/1');
      await submit();
      await settle();
      expect(alert()).toBe('No database.');
      const dataTransfer = { types: ['Files'], files: [new File(['d4:'], 'a.torrent')] };
      act(() => void backdrop().dispatchEvent(Object.assign(new Event('drop', { bubbles: true, cancelable: true }), { dataTransfer })));
      await settle();
      expect(fetch.mock.calls.some(([path]) => path.startsWith('/api/torrents'))).toBe(true);
    });

    it('shows why a playlist cannot be read', async () => {
      serve({ ...routes(), 'POST /api/playlist': { status: 422, body: { error: 'The playlist does not exist.' } } });
      await render(<AddSheet onClose={() => {}} />);
      type(field(), 'https://www.youtube.com/playlist?list=PL1');
      await submit();
      expect(alert()).toBe('The playlist does not exist.');
      expect(field().value).toContain('PL1');
    });
  });

  describe('the choices', () => {
    const row = () => document.querySelector<HTMLButtonElement>('.dl-choices');
    const option = (text: string) => [...document.querySelectorAll('.dl-choice label')].find((label) => label.textContent === text)!.querySelector('input')!;
    const choose = (text: string) => act(() => option(text).click());
    const groups = () => [...document.querySelectorAll('.dl-choice legend')].map((legend) => legend.textContent);
    const routes = { 'GET /api/choices': { body: choices() }, 'POST /api/downloads/batch': { body: { added: 1 } }, 'GET /api/downloads': { body: [] } };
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
        links: [{ url: 'https://ex.ample/v' }],
        incognito: false,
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
      expect(sent(fetch)).toEqual({ links: [{ url: 'https://ex.ample/v' }], incognito: false });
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
      act(() => document.querySelector<HTMLInputElement>('[name="incognito"]')!.click());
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
      expect(sent(fetch, '/api/torrents')).toEqual([{ hash: 'h', files: [0], without_vpn: true, incognito: true }]);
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
