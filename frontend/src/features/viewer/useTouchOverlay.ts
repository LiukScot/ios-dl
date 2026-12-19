import { useCallback, useEffect, useRef, useState, type PointerEvent } from 'react';

/** How long the buttons stay visible after the latest pointer activity. */
export const OVERLAY_SHOW_MS = 4000;
/** Travel that makes a press a drag. */
const DRAG = 8;

/**
 * Whether the buttons on the picture show. A tap or a click on the picture
 * shows or hides them, mouse movement shows them, and they hide again after
 * OVERLAY_SHOW_MS. Ported from GoonCave.
 */
export function useTouchOverlay(resetKey: number) {
  const [active, setActive] = useState(true);
  const gesture = useRef<{ id: number; x: number; y: number; moved: boolean; control: boolean } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const hideLater = useCallback(() => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setActive(false), OVERLAY_SHOW_MS);
  }, []);
  const show = useCallback(() => {
    setActive(true);
    hideLater();
  }, [hideLater]);

  useEffect(() => {
    gesture.current = null;
    show();
    return () => window.clearTimeout(timer.current);
  }, [resetKey, show]);

  const dragged = (event: PointerEvent, from: { x: number; y: number }) => Math.hypot(event.clientX - from.x, event.clientY - from.y) >= DRAG;

  return {
    active,
    handlers: {
      onPointerDownCapture: (event: PointerEvent) => {
        const control = (event.target as Element).closest('.viewer-btn') !== null;
        gesture.current = { id: event.pointerId, x: event.clientX, y: event.clientY, moved: false, control };
        // Held on a button, the buttons stay.
        if (control) window.clearTimeout(timer.current);
      },
      onPointerUpCapture: (event: PointerEvent) => {
        const press = gesture.current;
        if (!press || press.id !== event.pointerId) return;
        gesture.current = null;
        if (press.control) hideLater();
        else if (press.moved || dragged(event, press)) return;
        else if (active) {
          window.clearTimeout(timer.current);
          setActive(false);
        } else show();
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
      }
    }
  };
}
