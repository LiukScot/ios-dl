import { useInfiniteQuery, useMutation, useQueryClient, keepPreviousData } from '@tanstack/react-query';
import { ChevronDown, ChevronUp, ExternalLink, RotateCcw, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';

import { api, type Download, type HistoryEntry } from '../../lib/api';
import { useConfirm } from '../../lib/confirm';
import { bytes, when } from '../../lib/format';
import { t } from '../../lib/i18n';
import { useDownloads } from '../downloads/DownloadsPage';
import { isWebLink } from '../downloads/links';
import { title } from '../downloads/model';
import { KindIcon, Thumb } from '../downloads/Thumb';

const HISTORY_KEY = ['history'];
/** A pause in the typing, so a word is one request. */
const TYPING_MS = 250;

function Entry({ entry, download, onAgain, onRemove }: { entry: HistoryEntry; download?: Download; onAgain: () => void; onRemove: () => void }) {
  const [open, setOpen] = useState(false);
  const label = t(open ? 'seeding.hide' : 'seeding.show');
  const site = entry.kind === 'torrent' ? t('torrent.label') : entry.site;
  return (
    <li className="list-group-item">
      <div className={open ? 'dl-row dl-wrap' : 'dl-row'}>
        {download ? (
          <Thumb item={download} />
        ) : (
          <span className="dl-thumb">
            <KindIcon kind={entry.kind} />
          </span>
        )}
        <div className="dl-text">
          <div className="dl-title">{title(entry)}</div>
          <div className="dl-detail">{[site, bytes(entry.size), when(entry.finished_at)].join(' · ')}</div>
        </div>
        <button type="button" className="dl-icon-button" aria-expanded={open} aria-label={label} title={label} onClick={() => setOpen(!open)}>
          {open ? <ChevronUp aria-hidden /> : <ChevronDown aria-hidden />}
        </button>
      </div>
      {open && (
        <div className="dl-actions">
          <button type="button" className="btn btn-outline-light" onClick={onAgain}>
            <RotateCcw size={18} aria-hidden />
            {t('history.again')}
          </button>
          {isWebLink(entry.url) && (
            <a className="btn btn-outline-light" href={entry.url} target="_blank" rel="noreferrer">
              <ExternalLink size={18} aria-hidden />
              {t('history.open')}
            </a>
          )}
          <button type="button" className="btn btn-outline-light" onClick={onRemove}>
            <Trash2 size={18} aria-hidden />
            {t('history.remove')}
          </button>
        </div>
      )}
    </li>
  );
}

/** Every finished download, also after its files are gone. `onAgain` opens the
 *  add panel with a link. */
export function HistoryPage({ onAgain }: { onAgain: (link: string) => void }) {
  const confirm = useConfirm();
  const client = useQueryClient();
  const [query, setQuery] = useState('');
  const [search, setSearch] = useState('');
  useEffect(() => {
    const timer = setTimeout(() => setSearch(query.trim()), TYPING_MS);
    return () => clearTimeout(timer);
  }, [query]);
  const downloads = useDownloads().data;
  const pages = useInfiniteQuery({
    queryKey: [...HISTORY_KEY, search],
    queryFn: ({ pageParam }) => api.history(search, pageParam),
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.more ? page.entries.at(-1)?.id : undefined),
    placeholderData: keepPreviousData,
    // New entries on top would move the ones on screen.
    refetchOnWindowFocus: false
  });
  const refresh = () => client.invalidateQueries({ queryKey: HISTORY_KEY });
  const remove = useMutation({ mutationFn: api.removeHistory, onSettled: refresh });
  const clear = useMutation({ mutationFn: api.clearHistory, onSettled: refresh });
  const entries = pages.data?.pages.flatMap((page) => page.entries) ?? [];
  const error = remove.error ?? clear.error;
  const searching = query !== '' || search !== '';

  return (
    <>
      <h1 className="dl-heading">{t('history.title')}</h1>
      {(entries.length > 0 || searching) && (
        <div className="dl-row dl-history-tools">
          <input
            className="form-control"
            type="search"
            name="history"
            autoComplete="off"
            aria-label={t('history.search')}
            placeholder={t('history.search')}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <button
            type="button"
            className="btn btn-outline-light"
            onClick={async () => {
              const question = { title: t('history.clearQuestion'), text: t('history.clearText'), action: t('history.clear'), destructive: true };
              if (await confirm(question)) clear.mutate();
            }}
          >
            <Trash2 size={18} aria-hidden />
            {t('history.clear')}
          </button>
        </div>
      )}
      {pages.error && (
        <p className="dl-detail is-error" role="alert">
          {t('loadError', { error: pages.error.message })}
        </p>
      )}
      {error && (
        <p className="dl-detail is-error" role="alert">
          {error.message}
        </p>
      )}
      {entries.length > 0 && (
        <ul className="list-group-segmented dl-history">
          {entries.map((entry) => (
            <Entry
              key={entry.id}
              entry={entry}
              download={downloads?.find((item) => item.id === entry.download_id)}
              onAgain={() => onAgain(entry.url)}
              onRemove={() => remove.mutate(entry.id)}
            />
          ))}
        </ul>
      )}
      {pages.data && entries.length === 0 && (
        <p className="dl-empty" role="status">
          {searching ? t('history.none', { query: query.trim() }) : t('history.empty')}
        </p>
      )}
      {pages.hasNextPage && (
        <div className="dl-actions dl-more">
          <button type="button" className="btn btn-outline-light" disabled={pages.isFetching} onClick={() => pages.fetchNextPage()}>
            {t('history.more')}
          </button>
        </div>
      )}
    </>
  );
}
