import { ArrowLeft, ChevronLeft, ChevronRight, Download as SaveIcon, FileX2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { fileUrl, thumbnailUrl, type Download } from '../../lib/api';
import { t } from '../../lib/i18n';
import { fileKind, title } from '../downloads/model';
import { togglePlayback } from './playback';
import { useTouchOverlay } from './useTouchOverlay';
import { VideoPlayer } from './VideoPlayer';

/** A file of a download, with its position, which is its address on the server. */
interface Shown {
  index: number;
  path: string;
}

/** The files of a download the viewer can try to open. */
export const viewable = (item: Download): Shown[] =>
  item.status === 'done' ? item.files.map(({ path }, index) => ({ index, path })).filter(({ path }) => fileKind(path) !== 'other') : [];

function Slide({ item, file, current, fullscreen, onFullscreen }: { item: Download; file: Shown; current: boolean; fullscreen: boolean; onFullscreen?: () => void }) {
  const [broken, setBroken] = useState(false);
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    if (!current) video.current?.pause();
  }, [current]);
  const url = fileUrl(item.id, file.index);
  if (broken) {
    return (
      <div className="viewer-broken" role="alert">
        <FileX2 size={32} aria-hidden />
        <p>{t('viewer.broken')}</p>
        <a className="btn btn-primary" href={url} download>
          <SaveIcon size={18} aria-hidden />
          {t('action.save')}
        </a>
      </div>
    );
  }
  const shown = { src: `${url}?inline=true`, onError: () => setBroken(true) };
  const kind = fileKind(file.path);
  if (kind === 'image') return <img {...shown} alt={file.path} draggable={false} />;
  return (
    <VideoPlayer
      {...shown}
      video={video}
      autoPlay={current}
      preload="metadata"
      poster={kind === 'audio' ? thumbnailUrl(item.id) : undefined}
      fullscreen={fullscreen}
      onFullscreen={onFullscreen}
    />
  );
}

/** Shows the files of a finished download over the page, one at a time. They
 *  sit side by side in a strip that scrolls, so a swipe moves between them. */
export function Viewer({ item, onClose }: { item: Download; onClose: () => void }) {
  const files = viewable(item);
  const dialog = useRef<HTMLDialogElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(0);
  const [fullscreen, setFullscreen] = useState(false);
  const overlay = useTouchOverlay(at);
  const file = files[at];
  // Sound has no picture the controls would cover.
  const fixed = file !== undefined && fileKind(file.path) === 'audio';

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  // Turning the phone changes the width of a slide: the strip would stop between two.
  const latest = useRef(at);
  latest.current = at;
  useEffect(() => {
    const bar = strip.current;
    if (!bar) return;
    const watch = new ResizeObserver(() => bar.scrollTo({ left: latest.current * bar.clientWidth, behavior: 'instant' }));
    watch.observe(bar);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    const changed = () => setFullscreen(document.fullscreenElement !== null);
    document.addEventListener('fullscreenchange', changed);
    return () => document.removeEventListener('fullscreenchange', changed);
  }, []);

  const go = (to: number) => {
    const bar = strip.current;
    if (!bar || to < 0 || to >= files.length) return;
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    bar.scrollTo({ left: to * bar.clientWidth, behavior: still ? 'instant' : 'smooth' });
  };

  const onKey = (event: KeyboardEvent) => {
    const target = event.target;
    if (!(target instanceof Element)) return;
    if (target.closest('input')) return;
    if (event.key === 'ArrowLeft') go(at - 1);
    else if (event.key === 'ArrowRight') go(at + 1);
    else if (event.key === ' ' && !target.closest('button, a')) {
      event.preventDefault();
      togglePlayback(strip.current?.children[at]?.querySelector('video') ?? null);
    }
  };

  // On the window: focus leaves the dialog when its button or slide goes away.
  const latestKey = useRef(onKey);
  latestKey.current = onKey;
  useEffect(() => {
    const listen = (event: KeyboardEvent) => latestKey.current(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  const toggleFullscreen = () => {
    const change = document.fullscreenElement ? document.exitFullscreen() : frame.current?.requestFullscreen();
    change?.catch((error: unknown) => console.error('Could not change the full screen', error));
  };

  const name = title(item);
  return (
    <dialog ref={dialog} className="viewer" aria-label={name} onClose={onClose}>
      <div
        ref={frame}
        className={['viewer-frame', (overlay.active || fixed) && 'is-overlay-active', overlay.dismissed && 'is-overlay-dismissed'].filter(Boolean).join(' ')}
        {...overlay.handlers}
      >
        <div
          ref={strip}
          className="viewer-strip"
          onScroll={({ currentTarget: bar }) => {
            if (bar.clientWidth > 0) setAt(Math.max(0, Math.min(files.length - 1, Math.round(bar.scrollLeft / bar.clientWidth))));
          }}
        >
          {files.map((shown, position) => (
            <div key={shown.index} className="viewer-slide" inert={position !== at}>
              {Math.abs(position - at) <= 1 && (
                <Slide
                  item={item}
                  file={shown}
                  current={position === at}
                  fullscreen={fullscreen}
                  onFullscreen={document.fullscreenEnabled ? toggleFullscreen : undefined}
                />
              )}
            </div>
          ))}
        </div>
        <div className="viewer-bar">
          <button type="button" className="viewer-btn" aria-label={t('viewer.close')} title={t('viewer.close')} onClick={() => dialog.current?.close()}>
            <ArrowLeft aria-hidden />
          </button>
          <span className="viewer-title">{files.length > 1 ? t('viewer.position', { position: at + 1, count: files.length }) : name}</span>
          {file && (
            <a className="viewer-btn" href={fileUrl(item.id, file.index)} download aria-label={t('action.save')} title={t('action.save')}>
              <SaveIcon aria-hidden />
            </a>
          )}
        </div>
        {at > 0 && (
          <button type="button" className="viewer-btn viewer-arrow" aria-label={t('viewer.previous')} title={t('viewer.previous')} onClick={() => go(at - 1)}>
            <ChevronLeft aria-hidden />
          </button>
        )}
        {at < files.length - 1 && (
          <button type="button" className="viewer-btn viewer-arrow is-next" aria-label={t('viewer.next')} title={t('viewer.next')} onClick={() => go(at + 1)}>
            <ChevronRight aria-hidden />
          </button>
        )}
      </div>
    </dialog>
  );
}
