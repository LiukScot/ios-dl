import { useSyncExternalStore } from 'react';

const listeners = new Set<() => void>();

/** Moves to `path` inside the app without reloading the page. */
export function navigate(path: string) {
  window.history.pushState(null, '', path);
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  window.addEventListener('popstate', listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener('popstate', listener);
  };
}

/** The current path and query, updated on every navigation. */
export function useLocation(): URL {
  const href = useSyncExternalStore(subscribe, () => window.location.href);
  return new URL(href);
}
