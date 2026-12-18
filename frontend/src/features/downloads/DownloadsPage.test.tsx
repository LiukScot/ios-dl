import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { download } from '../../test/download';
import { render, serve, settle } from '../../test/render';
import { DownloadsPage } from './DownloadsPage';

describe('DownloadsPage', () => {
  it('shows a refused action as the server says it, not as a server that does not answer', async () => {
    serve({
      'GET /api/downloads': { body: [download({ id: 'r', status: 'running', title: 'Talk' })] },
      'POST /api/downloads/r/pause': { status: 409, body: { error: 'The download already finished.' } }
    });
    await render(<DownloadsPage />);
    await settle();
    const pause = document.querySelector<HTMLButtonElement>('button[aria-label="Pause"]')!;
    act(() => pause.click());
    await settle();
    const alert = document.querySelector('[role="alert"]')!;
    expect(alert.textContent).toBe('The download already finished.');
  });

  it('gives each state of the queue its own buttons, in queue order', async () => {
    serve({
      'GET /api/downloads': {
        body: [
          download({ id: 'ready', status: 'done', title: 'Song', finished_at: 2, files: [{ path: 'song.mp3', size: 1 }] }),
          download({ id: 'waiting', status: 'queued' }),
          download({ id: 'paused', status: 'paused', title: 'Talk' }),
          download({ id: 'album', status: 'done', title: 'Album', finished_at: 1, files: [{ path: 'a.jpg', size: 1 }, { path: 'b.jpg', size: 1 }] })
        ]
      }
    });
    await render(<DownloadsPage />);
    await settle();
    const rows = [...document.querySelectorAll('section:last-of-type .list-group-segmented > li')];
    const buttons = rows.map((row) => [...row.querySelectorAll('.dl-row [aria-label]')].map((button) => button.getAttribute('aria-label')));
    expect(buttons).toEqual([
      ['Remove', 'Resume'],
      ['Remove'],
      ['Delete from the server', 'Save to this device'],
      ['Delete from the server']
    ]);
    const links = [...rows[3].querySelectorAll('.dl-file-links a')].map((link) => link.getAttribute('href'));
    expect(links).toEqual(['/api/downloads/album/files/0', '/api/downloads/album/files/1']);
  });
});
