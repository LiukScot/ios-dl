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

  describe('the player', () => {
    const player = async () => {
      await open(item('a.mp4'));
      const video = document.querySelector('video')!;
      Object.defineProperty(video, 'duration', { value: 100, configurable: true });
      act(() => video.dispatchEvent(new Event('durationchange')));
      video.getBoundingClientRect = () => ({ left: 0, width: 300 }) as DOMRect;
      return video;
    };

    it('plays and pauses with the button and the space bar', async () => {
      const video = await player();
      let paused = true;
      Object.defineProperty(video, 'paused', { get: () => paused });
      video.play = vi.fn(async () => {
        paused = false;
        video.dispatchEvent(new Event('play'));
      });
      video.pause = vi.fn(() => {
        paused = true;
        video.dispatchEvent(new Event('pause'));
      });
      act(() => labelled('Play')!.click());
      expect(labelled('Pause')).not.toBeNull();
      key(strip(), ' ');
      expect(video.pause).toHaveBeenCalledOnce();
      expect(labelled('Play')).not.toBeNull();
    });

    it('skips ten seconds with a double click on a side, not in the middle', async () => {
      const video = await player();
      video.currentTime = 50;
      const twice = (clientX: number) => act(() => video.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, clientX })));
      twice(150);
      expect(video.currentTime).toBe(50);
      twice(280);
      expect(video.currentTime).toBe(60);
      twice(10);
      twice(10);
      expect(video.currentTime).toBe(40);
      video.currentTime = 95;
      twice(280);
      expect(video.currentTime).toBe(100);
    });

    it('skips with two quick taps', async () => {
      const video = await player();
      const touch = (type: string) => {
        const event = new Event(type, { bubbles: true });
        const at = [{ clientX: 290, clientY: 10 }];
        Object.assign(event, { touches: type === 'touchstart' ? at : [], changedTouches: at });
        act(() => video.dispatchEvent(event));
      };
      for (const type of ['touchstart', 'touchend', 'touchstart', 'touchend']) touch(type);
      expect(video.currentTime).toBe(10);
    });

    it('brings the sound back from a level of zero', async () => {
      const video = await player();
      act(() => {
        video.volume = 0;
        video.dispatchEvent(new Event('volumechange'));
      });
      act(() => labelled('Unmute')!.click());
      expect([video.muted, video.volume]).toEqual([false, 1]);
    });
  });

  describe('the controls', () => {
    const frame = () => document.querySelector('.viewer-frame')!;
    const pointer = (type: string, target: Element, at = 0) =>
      act(() => target.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'touch', clientX: at, clientY: 0 })));
    const shown = () => frame().classList.contains('is-overlay-active');

    it('hide on a tap on the picture, not on a swipe or a double tap', async () => {
      vi.useFakeTimers();
      await open(item('a.jpg', 'b.jpg'));
      const picture = document.querySelector('img')!;
      pointer('pointerdown', picture);
      pointer('pointerup', picture, 60);
      act(() => vi.advanceTimersByTime(400));
      expect(shown()).toBe(true);
      for (const type of ['pointerdown', 'pointerup', 'pointerdown', 'pointerup']) pointer(type, picture);
      act(() => vi.advanceTimersByTime(400));
      expect(shown()).toBe(true);
      pointer('pointerdown', picture);
      pointer('pointerup', picture);
      act(() => vi.advanceTimersByTime(400));
      expect(shown()).toBe(false);
      expect(frame().classList.contains('is-overlay-dismissed')).toBe(true);
      vi.useRealTimers();
    });

    it('go away when a press starts the video, and stay for a key', async () => {
      vi.useFakeTimers();
      await open(item('a.mp4'));
      const play = labelled('Play')!;
      document.querySelector('video')!.play = async () => {};
      const press = (detail: number) => {
        pointer('pointerdown', play);
        pointer('pointerup', play);
        act(() => play.dispatchEvent(new MouseEvent('click', { bubbles: true, detail })));
        act(() => vi.advanceTimersByTime(1));
      };
      press(0);
      expect(shown()).toBe(true);
      press(1);
      expect(shown()).toBe(false);
      act(() => frame().dispatchEvent(new PointerEvent('pointermove', { bubbles: true, pointerId: 1, pointerType: 'mouse' })));
      expect(shown()).toBe(true);
      vi.useRealTimers();
    });

    it('stay while the mouse holds one of them', async () => {
      vi.useFakeTimers();
      await open(item('a.mp4'));
      const mouse = (type: string) =>
        act(() => labelled('Position')!.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, pointerType: 'mouse' })));
      mouse('pointerdown');
      act(() => vi.advanceTimersByTime(5000));
      expect(shown()).toBe(true);
      mouse('pointerup');
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(false);
      vi.useRealTimers();
    });

    it('hide by themselves after four seconds, except over sound alone', async () => {
      vi.useFakeTimers();
      await open(item('a.jpg'));
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(false);
      document.body.replaceChildren();
      await open(item('a.mp3'));
      act(() => vi.advanceTimersByTime(4000));
      expect(shown()).toBe(true);
      vi.useRealTimers();
    });
  });
});
