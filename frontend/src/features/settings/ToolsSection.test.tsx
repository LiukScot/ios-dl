import { act } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { render, serve, settle } from '../../test/render';
import { ToolsSection } from './ToolsSection';

const tools = (patch = {}) => ({
  tools: [
    { name: 'yt-dlp', version: '2026.12.12', failure: null },
    { name: 'gallery-dl', version: '1.32.22', failure: null }
  ],
  checked_at: 1,
  checking: false,
  ...patch
});
const text = () => document.body.textContent!;
const button = () => document.querySelector('button')!;

describe('ToolsSection', () => {
  it('shows the problem in the row of the program that has it, with the version still in use', async () => {
    const [ytDlp, galleryDl] = tools().tools;
    serve({ 'GET /api/tools': { body: tools({ tools: [{ ...ytDlp, failure: 'checksum' }, { ...galleryDl, version: null }] }) } });
    await render(<ToolsSection />);
    await settle();
    const [first, second] = [...document.querySelectorAll('li')].map((row) => row.textContent);
    expect(first).toContain('2026.12.12');
    expect(first).toContain('its checksum is wrong');
    expect(second).toContain('It does not start');
  });

  it('follows a requested check until the new version is in use', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    try {
      const routes = { 'GET /api/tools': { body: tools({ checked_at: null }) }, 'POST /api/tools/check': { status: 202, body: tools({ checking: true }) } };
      serve(routes);
      await render(<ToolsSection />);
      await settle();
      expect(text()).toContain('No check has finished');
      act(() => button().click());
      await settle();
      expect(text()).toContain('Checking for new versions');
      expect(button().disabled).toBe(true);
      const [ytDlp, galleryDl] = tools().tools;
      routes['GET /api/tools'].body = tools({ tools: [{ ...ytDlp, version: '2027.01.03' }, galleryDl] });
      act(() => void vi.advanceTimersByTime(1000));
      await settle();
      expect(text()).toContain('2027.01.03');
      expect(text()).toContain('Last check: Jan 1, 1970');
      expect(button().disabled).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it('says when the server does not answer', async () => {
    serve({});
    await render(<ToolsSection />);
    await settle();
    expect(document.querySelector('[role="alert"]')!.textContent).toContain('The server does not answer');
  });
});
