import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Download as SaveIcon, FileAudio, FileVideo, Image, KeyRound, Link2, Pause, Play, RotateCcw, Trash2 } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { api, fileUrl, thumbnailUrl, type Download } from '../../lib/api';
import { speed } from '../../lib/format';
import { t } from '../../lib/i18n';
import { navigate } from '../../lib/navigation';
import { detail, group, percent, title } from './model';

export const DOWNLOADS_KEY = ['downloads'];

/** Polls fast while something moves and stops while the tab is hidden. */
export function useDownloads() {
  return useQuery({
    queryKey: DOWNLOADS_KEY,
    queryFn: api.downloads,
    refetchInterval: (query) =>
      query.state.data?.some((item) => item.status === 'running' || item.status === 'queued') ? 1000 : 10_000
  });
}

function KindIcon({ item }: { item: Download }) {
  if (item.status === 'queued' || item.kind === null) return <Link2 aria-hidden />;
  if (item.kind === 'image') return <Image aria-hidden />;
  if (item.kind === 'audio') return <FileAudio aria-hidden />;
  return <FileVideo aria-hidden />;
}

function IconButton({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" className="dl-icon-button" aria-label={label} title={label} onClick={onClick}>
      {children}
    </button>
  );
}

function useActions() {
  const client = useQueryClient();
  const refresh = () => client.invalidateQueries({ queryKey: DOWNLOADS_KEY });
  const pause = useMutation({ mutationFn: api.pause, onSettled: refresh });
  const resume = useMutation({ mutationFn: api.resume, onSettled: refresh });
  const remove = useMutation({ mutationFn: api.remove, onSettled: refresh });
  const error = pause.error ?? resume.error ?? remove.error;
  return { pause: pause.mutate, resume: resume.mutate, remove: remove.mutate, error };
}

type Actions = ReturnType<typeof useActions>;

function Thumb({ item }: { item: Download }) {
  const [missing, setMissing] = useState(false);
  return (
    <span className="dl-thumb">
      <KindIcon item={item} />
      {item.status === 'done' && !missing && <img src={thumbnailUrl(item.id)} alt="" loading="lazy" onError={() => setMissing(true)} />}
    </span>
  );
}

function Row({ item, children }: { item: Download; children?: ReactNode }) {
  return (
    <div className="dl-row">
      <Thumb item={item} />
      <div className="dl-text">
        <div className="dl-title">{title(item)}</div>
        <div className={item.status === 'failed' ? 'dl-detail is-error' : 'dl-detail'}>{detail(item)}</div>
      </div>
      {children}
    </div>
  );
}

function Failed({ item, actions }: { item: Download; actions: Actions }) {
  return (
    <li className="list-group-item">
      <Row item={item} />
      <div className="dl-actions" style={{ marginLeft: '3.5rem' }}>
        {item.error_kind === 'login' && (
          <button type="button" className="btn btn-primary" onClick={() => navigate(`/settings?site=${encodeURIComponent(item.site)}`)}>
            <KeyRound size={18} aria-hidden />
            {t('action.addCookie')}
          </button>
        )}
        <button type="button" className="btn btn-outline-light" onClick={() => actions.resume(item.id)}>
          <RotateCcw size={18} aria-hidden />
          {t('action.retry')}
        </button>
        <button type="button" className="btn btn-outline-light" onClick={() => actions.remove(item.id)}>
          <Trash2 size={18} aria-hidden />
          {t('action.remove')}
        </button>
      </div>
    </li>
  );
}

function Controls({ item, actions }: { item: Download; actions: Actions }) {
  const remove = (
    <IconButton label={t('action.remove')} onClick={() => actions.remove(item.id)}>
      <Trash2 aria-hidden />
    </IconButton>
  );
  switch (item.status) {
    case 'running':
      return (
        <IconButton label={t('action.pause')} onClick={() => actions.pause(item.id)}>
          <Pause aria-hidden />
        </IconButton>
      );
    case 'paused':
      return (
        <>
          {remove}
          <IconButton label={t('action.resume')} onClick={() => actions.resume(item.id)}>
            <Play aria-hidden />
          </IconButton>
        </>
      );
    case 'done': {
      const name = title(item);
      return (
        <>
          <IconButton label={t('action.removeFiles')} onClick={() => window.confirm(t('confirm.removeFiles', { name })) && actions.remove(item.id)}>
            <Trash2 aria-hidden />
          </IconButton>
          {item.files.length === 1 && (
            <a className="dl-icon-button" href={fileUrl(item.id, 0)} download aria-label={t('action.save')} title={t('action.save')}>
              <SaveIcon aria-hidden />
            </a>
          )}
        </>
      );
    }
    default:
      return remove;
  }
}

/** One row of the queue, whatever its state. */
function Item({ item, actions }: { item: Download; actions: Actions }) {
  const value = item.status === 'running' || item.status === 'paused' ? percent(item) : null;
  return (
    <li className="list-group-item">
      <Row item={item}>
        <Controls item={item} actions={actions} />
      </Row>
      {value !== null && (
        <div className="dl-bar" role="progressbar" aria-label={title(item)} aria-valuenow={value} aria-valuemin={0} aria-valuemax={100}>
          <span style={{ width: `${value}%` }} />
        </div>
      )}
      {item.status === 'done' && item.files.length > 1 && (
        <ul className="dl-file-links">
          {item.files.map((file, index) => (
            <li key={file.path}>
              <a className="dl-detail" href={fileUrl(item.id, index)} download aria-label={t('action.saveFile', { name: file.path })}>
                {file.path}
              </a>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

function Section({ title: heading, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2 className="dl-section-title">{heading}</h2>
      {children}
    </section>
  );
}

function Tile({ value, label, highlighted }: { value: string | number; label: string; highlighted?: boolean }) {
  return (
    <div className={highlighted ? 'dl-tile is-highlighted' : 'dl-tile'}>
      <span className="dl-tile-value">{value}</span>
      <span className="dl-tile-label">{label}</span>
    </div>
  );
}

export function DownloadsPage() {
  const { data, error } = useDownloads();
  const actions = useActions();
  const groups = group(data ?? []);
  return (
    <>
      <h1 className="dl-heading">{t('downloads.title')}</h1>
      <div className="dl-tiles">
        <Tile value={speed(groups.speed)} label={t('tiles.speed')} highlighted />
        <Tile value={groups.running} label={t('tiles.running')} />
        <Tile value={groups.queued} label={t('tiles.queued')} />
        <Tile value={groups.readyToday} label={t('tiles.readyToday')} />
      </div>
      {error && (
        <p className="dl-detail is-error" role="alert">
          {t('loadError', { error: error.message })}
        </p>
      )}
      {actions.error && (
        <p className="dl-detail is-error" role="alert">
          {actions.error.message}
        </p>
      )}
      {groups.attention.length > 0 && (
        <Section title={t('section.attention')}>
          <ul className="list-group-segmented">
            {groups.attention.map((item) => (
              <Failed key={item.id} item={item} actions={actions} />
            ))}
          </ul>
        </Section>
      )}
      {groups.queue.length > 0 && (
        <Section title={t('section.queue')}>
          <ul className="list-group-segmented">
            {groups.queue.map((item) => (
              <Item key={item.id} item={item} actions={actions} />
            ))}
          </ul>
        </Section>
      )}
      {data && data.length === 0 && <p className="dl-empty">{t('empty')}</p>}
    </>
  );
}
