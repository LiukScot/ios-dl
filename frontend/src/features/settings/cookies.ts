/** The stored sites that answer `query`: first the site itself and the
 *  sites a typed address belongs to (`old.reddit.com` finds `reddit.com`),
 *  then those whose name contains it, so a cut list still shows the site.
 *  An empty query finds nothing, so a browser's hundreds of sites stay hidden. */
export function findSites(domains: string[], query: string): string[] {
  const needle = query.trim().toLowerCase().replace(/^www\./, '');
  if (!needle) return [];
  const owns = (domain: string) => needle === domain || needle.endsWith(`.${domain}`);
  return [...domains.filter(owns), ...domains.filter((domain) => !owns(domain) && domain.includes(needle))];
}

/** The newest save time, or `null` with no cookie. */
export function lastUpdate(sites: { updated_at: number }[]): number | null {
  return sites.reduce<number | null>((latest, site) => Math.max(latest ?? 0, site.updated_at), null);
}
