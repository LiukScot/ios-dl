import { useCallback, useEffect, useRef, useState, type MouseEvent, type PointerEvent } from 'react';

import { DOUBLE_TAP_MS } from './useTouchDoubleTap';

/** How long the controls stay visible after the latest pointer activity. */
export const OVERLAY_SHOW_MS = 4000;

// How long a mouse click waits to see that no second click, a double click, follows
// (a touch waits DOUBLE_TAP_MS).
// Shorter than the system's double-click interval would let slow double clicks
// through as two single clicks; longer makes the click feel late.
const DOUBLE_CLICK_MS = 250;
/** Travel that makes a press a drag. */
const DRAG = 8;

const OVERLAY_CONTROL = '.viewer-btn, .video-controls';

/** Whether this press is on the Play button of a paused video, so it starts playback. */
const startsPlayback = (target: Element): boolean => target.closest('.video-controls-play:not(.is-playing)') !== null;

/**
 * Whether the controls on the picture show. A tap or a click on the picture
 * shows or hides them, mouse movement shows them, and they hide again after
 * OVERLAY_SHOW_MS. `dismissed` is a hide the person asked for, which also
 * holds over a paused video. Ported from GoonCave.
 */
export function useTouchOverlay(resetKey: number) {
  const [active, setActive] = useState(true);
  const [dismissed, setDismissed] = useState(false);
  const gesture = useRef<{ id: number; x: number; y: number; moved: boolean; control: boolean } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const clickTimer = useRef<number | undefined>(undefined);
  const hideLater = useCallback(() => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setActive(false), OVERLAY_SHOW_MS);
  }, []);
  const show = useCallback(() => {
    setActive(true);
    setDismissed(false);
    hideLater();
  }, [hideLater]);
  const toggle = () => {
    if (!active) {
      show();
      return;
    }
    window.clearTimeout(timer.current);
    setActive(false);
    setDismissed(true);
  };

  useEffect(() => {
    gesture.current = null;
    show();
    return () => {
      window.clearTimeout(timer.current);
      window.clearTimeout(clickTimer.current);
      clickTimer.current = undefined;
    };
  }, [resetKey, show]);

  const dragged = (event: PointerEvent, from: { x: number; y: number }) => Math.hypot(event.clientX - from.x, event.clientY - from.y) >= DRAG;

  return {
    active,
    dismissed,
    handlers: {
      onPointerDownCapture: (event: PointerEvent) => {
        const control = (event.target as Element).closest(OVERLAY_CONTROL) !== null;
        gesture.current = { id: event.pointerId, x: event.clientX, y: event.clientY, moved: false, control };
        // Held on a control, the controls stay. They are not shown here: iOS drops the click of
        // a tap that makes something appear while the finger is down, as if it were a hover.
        if (control) window.clearTimeout(timer.current);
      },
      onPointerUpCapture: (event: PointerEvent) => {
        const press = gesture.current;
        if (!press || press.id !== event.pointerId) return;
        gesture.current = null;
        if (press.control) {
          // The controls show, or hide for Play, on the click that follows (onClickCapture).
          hideLater();
          return;
        }
        if (press.moved || dragged(event, press)) return;
        // The second tap or click of a double one is the video's (skip): the controls stay as they were.
        if (clickTimer.current !== undefined) {
          window.clearTimeout(clickTimer.current);
          clickTimer.current = undefined;
          return;
        }
        clickTimer.current = window.setTimeout(
          () => {
            clickTimer.current = undefined;
            toggle();
          },
          event.pointerType === 'touch' ? DOUBLE_TAP_MS : DOUBLE_CLICK_MS
        );
      },
      onPointerCancelCapture: (event: PointerEvent) => {
        if (gesture.current?.id !== event.pointerId) return;
        const { control } = gesture.current;
        gesture.current = null;
        if (control) show();
      },
      onPointerMoveCapture: (event: PointerEvent) => {
        const press = gesture.current?.id === event.pointerId ? gesture.current : null;
        if (press) press.moved ||= dragged(event, press);
        else if (event.pointerType === 'mouse') show();
      },
      onClickCapture: (event: MouseEvent) => {
        const target = event.target as Element;
        if (!target.closest(OVERLAY_CONTROL)) return;
        // From the keyboard (detail 0) the controls stay: the focused button would vanish.
        if (startsPlayback(target) && event.detail > 0) {
          // Play puts the controls away: the video is what the person wants to see. After the
          // button's own click, which runs next.
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => setActive(false), 0);
          return;
        }
        show();
      }
    }
  };
}
