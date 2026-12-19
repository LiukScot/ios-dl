import { useRef, type TouchEvent } from 'react';

/** The longest gap between two taps that still makes a double tap. */
export const DOUBLE_TAP_MS = 300;
/** How far a finger may move during a tap, and how far apart two taps of a pair may land. */
const TAP_SLOP = 24;

type Tap = { at: number; x: number; y: number };

/**
 * Two quick taps in the same place, read from the touches. iOS does not
 * reliably turn them into a `dblclick`, so nothing that waits for one hears them.
 */
export function useTouchDoubleTap(onDoubleTap: (event: TouchEvent, x: number) => void) {
  const start = useRef<Tap | null>(null);
  const lastTap = useRef<Tap | null>(null);
  return {
    onTouchStart: (event: TouchEvent) => {
      const touch = event.touches[0];
      start.current = event.touches.length === 1 && touch ? { at: performance.now(), x: touch.clientX, y: touch.clientY } : null;
    },
    onTouchEnd: (event: TouchEvent) => {
      const began = start.current;
      start.current = null;
      const touch = event.changedTouches[0];
      if (!began || event.touches.length > 0 || !touch) return;
      const tap = { at: performance.now(), x: touch.clientX, y: touch.clientY };
      const previous = lastTap.current;
      lastTap.current = null;
      // A drag or a long press is not a tap.
      if (Math.hypot(tap.x - began.x, tap.y - began.y) > TAP_SLOP || tap.at - began.at > DOUBLE_TAP_MS) return;
      const pair = previous && tap.at - previous.at <= DOUBLE_TAP_MS && Math.hypot(tap.x - previous.x, tap.y - previous.y) <= TAP_SLOP;
      if (pair) onDoubleTap(event, tap.x);
      else lastTap.current = tap;
    }
  };
}
