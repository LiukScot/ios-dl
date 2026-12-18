import { useQuery } from '@tanstack/react-query';

import { api } from '../../lib/api';
import { asksFirst } from './model';

export const TORRENTS_KEY = ['torrents'];

/** Whether the VPN is on, and the torrent settings. Both change rarely, so
 *  it asks less often than the downloads list. */
export function useTorrents() {
  return useQuery({ queryKey: TORRENTS_KEY, queryFn: api.torrents, refetchInterval: 30_000 });
}

/** Whether a torrent that stopped for lack of a VPN still needs the owner's
 *  word. Not once the VPN is set up: the consent would outlast it. */
export function useAsksFirst() {
  const { data } = useTorrents();
  return !data || asksFirst(data);
}
