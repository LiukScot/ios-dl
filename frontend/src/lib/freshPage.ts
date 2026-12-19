const SCRIPT = 'script[type="module"][src]';
const source = (page: Document) => page.querySelector(SCRIPT)?.getAttribute('src');

/** Reloads the page when the server has a newer one. A page left open, or an
 *  app on the Home Screen, would otherwise run the old code after an update. */
async function reloadIfOld() {
  if (document.visibilityState !== 'visible') return;
  const response = await fetch('/', { cache: 'no-cache' });
  if (!response.ok) return;
  const latest = source(new DOMParser().parseFromString(await response.text(), 'text/html'));
  // A reload would lose what is being typed or chosen; the next return checks again.
  const busy = document.querySelector('[role="dialog"], dialog[open]') ?? document.activeElement?.matches('input, textarea');
  if (latest && latest !== source(document) && !busy) window.location.reload();
}

/** Checks each time the user comes back to the page. */
export function watchForUpdates() {
  document.addEventListener('visibilitychange', () => {
    // The server may be restarting: the next return checks again.
    reloadIfOld().catch((error: unknown) => console.warn('[developer] Could not check for a newer page', error));
  });
}
