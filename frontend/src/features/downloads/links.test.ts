import { afterEach, describe, expect, it, vi } from 'vitest';

import { playlistLink } from './links';

describe('playlistLink', () => {
  afterEach(() => void vi.unstubAllGlobals());

  it.each([
    ['https://www.youtube.com/playlist?list=PL1', 'whole'],
    ['https://youtube.com/@BlenderStudio/videos', 'whole'],
    ['https://m.youtube.com/channel/UC1', 'whole'],
    ['https://soundcloud.com/someone/sets/songs', 'whole'],
    ['https://www.youtube.com/watch?v=a&list=PL1', 'inside'],
    ['https://youtu.be/a?list=PL1', 'inside'],
    ['https://www.youtube.com/watch?v=a', null],
    ['https://notyoutube.com/@someone', null],
    ['https://ex.ample/sets/', null],
    ['magnet:?xt=urn:btih:a', null],
    ['not a link', null]
  ])('%s is %s', (link, kind) => {
    expect(playlistLink(link)).toBe(kind);
  });

  it('works on Safari 16, which has no URL.canParse', () => {
    vi.stubGlobal('URL', Object.assign(class extends URL {}, { canParse: undefined }));
    expect(playlistLink('https://www.youtube.com/playlist?list=PL1')).toBe('whole');
  });
});
