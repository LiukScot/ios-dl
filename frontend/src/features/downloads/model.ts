import type { Download } from '../../lib/api';
import { bytes, date, duration, isToday, speed, time } from '../../lib/format';
import { t, tCount } from '../../lib/i18n';

export interface Groups {
  attention: Download[];
  /** Running and paused, then queued, then ready with the newest first. */
  queue: Download[];
  running: number;
  queued: number;
  speed: number;
  readyToday: number;
}

/** Splits the list the server sends into the page's sections. */
export function group(items: Download[], now = new Date()): Groups {
  const by = (status: Download['status'][]) => items.filter((item) => status.includes(item.status));
  const ready = by(['done']).sort((a, b) => (b.finished_at ?? 0) - (a.finished_at ?? 0));
  const active = by(['running', 'paused']);
  const queued = by(['queued']);
  return {
    attention: by(['failed']),
    queue: [...active, ...queued, ...ready],
    running: active.filter((item) => item.status === 'running').length,
    queued: queued.length,
    speed: active.reduce((sum, item) => sum + (item.status === 'running' ? item.speed : 0), 0),
    readyToday: ready.filter((item) => item.finished_at !== null && isToday(item.finished_at, now)).length
  };
}

export function title(item: Download): string {
  return item.title ?? item.url.replace(/^https?:\/\/(www\.)?/, '');
}

/** 0 to 100, or null when the total is unknown. */
export function percent(item: Download): number | null {
  if (!item.total) return null;
  return Math.min(100, Math.round((item.received / item.total) * 100));
}

/** The line under a download's title. A ready download shows the time it
 *  finished today, or the date it finished before. */
export function detail(item: Download, now = new Date()): string {
  const parts = [item.site];
  switch (item.status) {
    case 'queued':
      return `${t('detail.queued')} · ${item.site}`;
    case 'paused':
      parts.push(t('detail.paused'));
      break;
    case 'running':
      if (item.files_done > 0) {
        parts.push(tCount('detail.files', item.files_done));
      } else if (item.received > 0) {
        parts.push(item.total ? t('detail.of', { received: bytes(item.received), total: bytes(item.total) }) : bytes(item.received));
        if (item.speed > 0) parts.push(speed(item.speed));
        if (item.eta !== null) parts.push(t('detail.eta', { time: duration(item.eta) }));
      } else {
        parts.push(t('detail.starting'));
      }
      break;
    case 'done': {
      const size = item.files.reduce((sum, file) => sum + file.size, 0);
      if (item.files.length > 1) parts.push(tCount('detail.files', item.files.length));
      parts.push(bytes(size));
      if (item.finished_at !== null) parts.push(isToday(item.finished_at, now) ? time(item.finished_at) : date(item.finished_at));
      break;
    }
    case 'failed':
      return item.error_kind === 'login' ? t('error.login') : (item.error ?? '');
  }
  return parts.join(' · ');
}
