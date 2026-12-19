import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { watchForUpdates } from './freshPage';

const page = (script: string) => `<!doctype html><html><head><script type="module" src="/assets/${script}.js"></script></head><body></body></html>`;

describe('watchForUpdates', () => {
  const reload = vi.fn();
  const comeBack = async (answer: () => Promise<Response>) => {
    const fetch = vi.fn(answer);
    vi.stubGlobal('fetch', fetch);
    document.dispatchEvent(new Event('visibilitychange'));
    await new Promise((resolve) => setTimeout(resolve, 0));
    return fetch;
  };
  const served = (script: string, status = 200) => async () => new Response(page(script), { status });

  beforeAll(watchForUpdates);
  beforeEach(() => {
    const script = document.createElement('script');
    script.type = 'text/plain';
    script.setAttribute('src', '/assets/old.js');
    document.head.append(script);
    script.setAttribute('type', 'module');
    vi.spyOn(window.location, 'reload').mockImplementation(reload);
  });
  afterEach(() => {
    document.head.replaceChildren();
    document.body.replaceChildren();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    reload.mockClear();
  });

  it('reloads a page older than the one the server has', async () => {
    await comeBack(served('new'));
    expect(reload).toHaveBeenCalledOnce();
  });

  it('keeps the page when it is the latest or the server does not answer with one', async () => {
    await comeBack(served('old'));
    await comeBack(served('new', 502));
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    await comeBack(() => Promise.reject(new TypeError('offline')));
    expect(warn).toHaveBeenCalledOnce();
    expect(reload).not.toHaveBeenCalled();
  });

  it('does not lose an open panel or a field in use', async () => {
    document.body.innerHTML = '<div role="dialog"></div>';
    await comeBack(served('new'));
    document.body.innerHTML = '<dialog open></dialog>';
    await comeBack(served('new'));
    document.body.innerHTML = '<input />';
    document.querySelector('input')?.focus();
    await comeBack(served('new'));
    expect(reload).not.toHaveBeenCalled();
  });

  it('asks nothing when the page goes to the background', async () => {
    vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
    expect(await comeBack(served('new'))).not.toHaveBeenCalled();
  });
});
