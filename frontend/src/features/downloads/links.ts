/** The most links added at once, and the most videos of a playlist shown. The
 *  server refuses more. */
export const LINK_LIMIT = 500;

/** The links typed or pasted in the add panel, one per line, each once. */
export function typedLinks(text: string): string[] {
  const lines = text.split('\n').map((line) => line.trim());
  return [...new Set(lines.filter((line) => line !== ''))];
}

export const isMagnet = (text: string) => /^\s*magnet:/i.test(text);

function parse(link: string): URL | null {
  if (/\s/.test(link)) return null;
  // `URL.canParse` is missing before Safari 17.
  try {
    const url = new URL(link);
    return /^https?:$/.test(url.protocol) ? url : null;
  } catch {
    return null;
  }
}

export const isWebLink = (link: string) => parse(link) !== null;

const YOUTUBE = /^((www|m|music)\.)?youtube\.com$/;

/** Whether a link is a playlist or a channel (`whole`), or one video opened
 *  from a playlist (`inside`). It knows YouTube and the words most sites put
 *  in the address; any other link counts as one download. */
export function playlistLink(link: string): 'whole' | 'inside' | null {
  const url = parse(link);
  if (!url) return null;
  if (YOUTUBE.test(url.hostname) || url.hostname === 'youtu.be') {
    if (/^\/(playlist$|@|channel\/|c\/|user\/)/.test(url.pathname)) return 'whole';
    return url.searchParams.has('list') ? 'inside' : null;
  }
  return /\/(playlists?|sets|albums?|showcase)\/./.test(url.pathname) ? 'whole' : null;
}
