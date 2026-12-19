import { act } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { download } from '../../test/download';
import { render } from '../../test/render';
import { Viewer, viewable } from './Viewer';

const WIDTH = 400;
const item = (...paths: string[]) => download({ id: 'd', status: 'done', title: 'Lake', files: paths.map((path) => ({ path, size: 1 })) });
const strip = () => document.querySelector<HTMLElement>('.viewer-strip')!;
const labelled = (label: string) => document.querySelector<HTMLElement>(`[aria-label="${label}"]`);
const saved = () => labelled('Save to this device')!.getAttribute('href');
const key = (target: Element, name: string) => act(() => target.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })));

async function open(files: ReturnType<typeof item>, onClose = () => {}) {
  await render(<Viewer item={files} onClose={onClose} />);
  const bar = strip();
  Object.defineProperty(bar, 'clientWidth', { value: WIDTH });
  // The page has no layout here: the strip arrives at once.
  bar.scrollTo = ((to: ScrollToOptions) => {
    bar.scrollLeft = to.left!;
    bar.dispatchEvent(new Event('scroll'));
  }) as typeof bar.scrollTo;
}

describe('Viewer', () => {
  it('opens pictures, video and audio of a finished download only', () => {
    const files = ['a.jpg', 'notes.txt', 'b.mkv', 'c.mp3'];
    expect(viewable(item(...files)).map(({ index }) => index)).toEqual([0, 2, 3]);
    expect(viewable({ ...item(...files), status: 'paused' })).toEqual([]);
  });

  it('moves between the files and saves the one on screen', async () => {
    await open(item('a.jpg', 'notes.txt', 'b.jpg', 'c.jpg'));
    expect(document.querySelector('.viewer-title')!.textContent).toBe('1 of 3');
    expect(labelled('Previous')).toBeNull();
    expect(document.querySelectorAll('img'), 'only the neighbours load').toHaveLength(2);
    act(() => labelled('Next')!.click());
    expect(saved()).toBe('/api/downloads/d/files/2');
    key(strip(), 'ArrowRight');
    expect(saved()).toBe('/api/downloads/d/files/3');
    expect(labelled('Next')).toBeNull();
    key(strip(), 'ArrowRight');
    key(strip(), 'ArrowLeft');
    expect(document.querySelector('.viewer-title')!.textContent).toBe('2 of 3');
  });

  it('moves one file for a key, without the browser scrolling too', async () => {
    await open(item('a.jpg', 'b.jpg', 'c.jpg'));
    const event = new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true, cancelable: true });
    act(() => strip().dispatchEvent(event));
    expect(event.defaultPrevented).toBe(true);
    expect(document.querySelector('.viewer-title')!.textContent).toBe('2 of 3');
  });

  it('hears the keys after the focused button goes away', async () => {
    await open(item('a.jpg', 'b.jpg'));
    act(() => labelled('Next')!.click());
    expect(labelled('Next')).toBeNull();
    key(document.body, 'ArrowLeft');
    expect(document.querySelector('.viewer-title')!.textContent).toBe('1 of 2');
  });

  it('pauses a video that leaves the screen', async () => {
    await open(item('a.mp4', 'b.mp4'));
    const pause = vi.spyOn(document.querySelector('video')!, 'pause');
    act(() => labelled('Next')!.click());
    expect(pause).toHaveBeenCalled();
  });

  it('offers to save a file the browser cannot open', async () => {
    await open(item('film.mkv'));
    expect(document.querySelector('video')!.getAttribute('src')).toBe('/api/downloads/d/files/0?inline=true');
    act(() => document.querySelector('video')!.dispatchEvent(new Event('error')));
    const alert = document.querySelector('[role="alert"]')!;
    expect(alert.textContent).toContain('cannot open this file');
    expect(alert.querySelector('a')!.getAttribute('href')).toBe('/api/downloads/d/files/0');
  });

  it('closes with its button', async () => {
    const onClose = vi.fn();
    await open(item('a.jpg'), onClose);
    act(() => labelled('Close')!.click());
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("gives a video the browser's controls, and leaves it its keys", async () => {
    await open(item('a.mp4', 'b.jpg'));
    const video = document.querySelector('video')!;
    expect(video.controls).toBe(true);
    key(video, 'ArrowRight');
    expect(document.querySelector('.viewer-title')!.textContent).toBe('1 of 2');
  });

  describe('the buttons', () => {
    const frame = () => document.querySelector('.viewer-frame')!;
    const pointer = (type: string, target: Element, at = 0) =>
      act(() => target.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'touch', clientX: at, clientY: 0 })));
    const shown = () => frame().classList.contains('is-overlay-active');

    it('hide and come back on a tap on the picture, not on a swipe', async () => {
      await open(item('a.jpg', 'b.jpg'));
      const picture = document.querySelector('img')!;
      pointer('pointerdown', picture);
      pointer('pointerup', picture, 60);
      expect(shown()).toBe(true);
      for (const after of [false, true]) {
        pointer('pointerdown', picture);
        pointer('pointerup', picture);
        expect(shown()).toBe(after);
      }
    });

    it('come back when the mouse moves, and stay while it holds one of them', async () => {
      vi.useFakeTimers();
      await open(item('a.jpg'));
      const mouse = (type: string) =>
        act(() => labelled('Close')!.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'mouse' })));
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(false);
      mouse('pointermove');
      expect(shown()).toBe(true);
      mouse('pointerdown');
      act(() => vi.advanceTimersByTime(5000));
      expect(shown()).toBe(true);
      mouse('pointerup');
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(false);
      vi.useRealTimers();
    });

    it('stay beside a player, also after a tap on it', async () => {
      vi.useFakeTimers();
      await open(item('a.mp4'));
      const video = document.querySelector('video')!;
      pointer('pointerdown', video);
      pointer('pointerup', video);
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(true);
      vi.useRealTimers();
    });
  });
});
