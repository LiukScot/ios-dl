import { describe, expect, it } from 'vitest';

import { findSites, lastUpdate } from './cookies';

const domains = ['instagram.com', 'i.instagram.com', 'reddit.com', 'youtube.com'];

describe('findSites', () => {
  it('finds nothing until something is typed', () => {
    expect(findSites(domains, '  ')).toEqual([]);
  });

  it('finds sites whose name contains the text', () => {
    expect(findSites(domains, 'INSTA')).toEqual(['instagram.com', 'i.instagram.com']);
  });

  it('finds the site an address belongs to', () => {
    expect(findSites(domains, 'www.old.reddit.com')).toEqual(['reddit.com']);
    expect(findSites(domains, 'notreddit.com')).toEqual([]);
  });

  it('lists the site itself before the names that only contain it', () => {
    const google = ['accounts.google.com', 'ads.google.com', 'google.com', 'mail.google.com'];
    expect(findSites(google, 'google.com')[0]).toBe('google.com');
    expect(findSites(google, 'mail.google.com')).toEqual(['google.com', 'mail.google.com']);
  });
});

describe('lastUpdate', () => {
  it('is the newest save, or null without cookies', () => {
    expect(lastUpdate([{ updated_at: 5 }, { updated_at: 9 }, { updated_at: 7 }])).toBe(9);
    expect(lastUpdate([])).toBeNull();
  });
});
