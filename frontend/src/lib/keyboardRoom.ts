import { useEffect, useState } from 'react';

/** Where the on-screen keyboard leaves a panel fixed to the bottom of the page:
 *  `inset` is how far to raise it, `visible` the height left above the keyboard,
 *  both in pixels. Null with no keyboard. From GoonCave's SearchPanel. */
export function useKeyboardRoom(): { inset: number; visible: number } | null {
  const [room, setRoom] = useState<{ inset: number; visible: number } | null>(null);
  useEffect(() => {
    const viewport = window.visualViewport;
    if (!viewport) return;
    const measure = () => {
      // iOS shrinks innerHeight with the keyboard; the layout height, which fixed panels sit on, stays.
      // The scale leaves out a page zoomed with two fingers, which shows less of it too.
      const covered = document.documentElement.clientHeight - viewport.height * viewport.scale;
      // iOS may also pan what is visible down to the end of the page, past which the keyboard then sits.
      const inset = Math.max(0, covered - viewport.offsetTop);
      setRoom(covered >= 1 ? { inset, visible: viewport.height } : null);
    };
    measure();
    viewport.addEventListener('resize', measure);
    viewport.addEventListener('scroll', measure);
    return () => {
      viewport.removeEventListener('resize', measure);
      viewport.removeEventListener('scroll', measure);
    };
  }, []);
  return room;
}
