import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { FileUp } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type AnimationEvent, type CSSProperties, type DragEvent, type FormEvent } from 'react';

import { api, ApiError, NEEDS_CONSENT, type Choices } from '../../lib/api';
import { t } from '../../lib/i18n';
import { useKeyboardRoom } from '../../lib/keyboardRoom';
import { DOWNLOADS_KEY } from './DownloadsPage';
import { LinkChoices } from './LinkChoices';
import { TorrentFiles, VpnWarning } from './TorrentFiles';

const CHOICES_KEY = ['choices'];

/** A magnet link or a .torrent file, to read before choosing its files. */
interface Source {
  torrent: string | File;
  consented: boolean;
}

const hasFiles = (event: DragEvent) => event.dataTransfer.types.includes('Files');

const isMagnet = (text: string) => /^\s*magnet:/i.test(text);

/** The panel the corner + button opens, for a link, a magnet or a .torrent
 *  file. Escape or a tap outside closes it. It rises from the bottom and sinks
 *  back before `onClose` unmounts it. */
export function AddSheet({ onClose }: { onClose: () => void }) {
  const [url, setUrl] = useState('');
  const [closing, setClosing] = useState(false);
  const close = useCallback(() => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) onClose();
    else setClosing(true);
  }, [onClose]);
  const field = useRef<HTMLInputElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  // The page re-renders on every poll; the Escape handler reads the newest close without refocusing the field.
  const latestClose = useRef(close);
  latestClose.current = close;
  // A press that starts in the panel and ends on the backdrop (selecting the link) is not a tap outside.
  const pressedOutside = useRef(false);
  const client = useQueryClient();
  const added = async () => {
    await client.invalidateQueries({ queryKey: DOWNLOADS_KEY });
    close();
  };
  const last = useQuery({ queryKey: CHOICES_KEY, queryFn: api.choices });
  const [changed, setChanged] = useState<Choices>();
  const choices = changed ?? last.data;
  const add = useMutation({
    mutationFn: api.add,
    onSuccess: (_, sent) => {
      if (sent.choices) client.setQueryData(CHOICES_KEY, sent.choices);
      return added();
    }
  });
  // Closing the panel ends the search for people who share the magnet.
  const reading = useRef<AbortController>(null);
  const read = useMutation({
    mutationFn: ({ torrent, consented }: Source) => {
      reading.current?.abort();
      reading.current = new AbortController();
      const { signal } = reading.current;
      return typeof torrent === 'string' ? api.readMagnet(torrent.trim(), consented, signal) : api.readTorrentFile(torrent, signal);
    }
  });
  const asks = read.error instanceof ApiError && read.error.status === NEEDS_CONSENT;
  const error = add.error ?? (asks ? null : read.error);
  const pending = add.isPending || read.isPending;
  const keyboard = useKeyboardRoom();

  useEffect(() => {
    field.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') latestClose.current();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      reading.current?.abort();
    };
  }, []);

  const closed = (event: AnimationEvent) => {
    if (event.animationName === 'dl-sheet-out') onClose();
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    add.reset();
    read.reset();
    if (isMagnet(url)) read.mutate({ torrent: url, consented: asks });
    else add.mutate({ url, choices });
  };

  const readFile = (file: File | undefined) => {
    if (!file || pending) return;
    add.reset();
    read.mutate({ torrent: file, consented: false });
  };
  // A dragged link is left to the browser, which writes it in the field.
  const drop = (event: DragEvent) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (!read.data) readFile(event.dataTransfer.files[0]);
  };

  return (
    <div
      className="dl-sheet-backdrop"
      data-closing={closing || undefined}
      style={
        keyboard
          ? ({ '--keyboard-inset': `${keyboard.inset}px`, '--panel-room': `${keyboard.visible}px`, '--panel-safe-bottom': '0px' } as CSSProperties)
          : undefined
      }
      onPointerDown={(event) => {
        pressedOutside.current = event.target === event.currentTarget;
      }}
      onClick={(event) => pressedOutside.current && event.target === event.currentTarget && close()}
      onDragOver={(event) => hasFiles(event) && event.preventDefault()}
      onDrop={drop}
    >
      <div className="dl-sheet" role="dialog" aria-modal="true" aria-labelledby="add-title" onAnimationEnd={closed}>
        {read.data ? (
          <TorrentFiles draft={read.data} consented={read.variables.consented} onAdded={added} onCancel={close} />
        ) : (
          <form onSubmit={submit}>
            <h2 id="add-title" className="appearance-group-title">
              {t('add.title')}
            </h2>
            <label className="sr-only" htmlFor="add-url">
              {t('add.label')}
            </label>
            <input
              id="add-url"
              ref={field}
              className="form-control"
              style={{ height: '3rem', fontSize: '1rem' }}
              type="url"
              inputMode="url"
              autoComplete="off"
              placeholder={t('add.placeholder')}
              value={url}
              disabled={read.isPending}
              onChange={(event) => {
                setUrl(event.target.value);
                // The consent was asked for the link that was there before.
                if (asks) read.reset();
              }}
              required
            />
            {!isMagnet(url) && (
              <LinkChoices
                choices={choices}
                note={last.error && !choices ? t('loadError', { error: last.error.message }) : t(changed ? 'choices.kept' : 'choices.same')}
                onChange={setChanged}
              />
            )}
            {read.isPending && typeof read.variables.torrent === 'string' && (
              <p className="dl-note" role="status" style={{ marginTop: '0.875rem' }}>
                {t('torrent.reading')}
              </p>
            )}
            {asks && <VpnWarning />}
            {error && (
              <p className="dl-detail is-error" role="alert">
                {error.message}
              </p>
            )}
            {/* No `accept`: iOS greys out the files whose extension it does not know. */}
            <input
              ref={picker}
              type="file"
              hidden
              onChange={(event) => {
                readFile(event.target.files?.[0]);
                event.target.value = '';
              }}
            />
            <div className="dl-actions" style={{ marginTop: '1rem' }}>
              {!asks && (
                <button type="button" className="btn btn-outline-light" disabled={pending} onClick={() => picker.current?.click()}>
                  <FileUp size={18} aria-hidden />
                  {t('torrent.file')}
                </button>
              )}
              <div className="dl-actions" style={{ marginTop: 0, marginLeft: 'auto' }}>
                <button type="button" className="btn btn-outline-light" onClick={close}>
                  {t('action.cancel')}
                </button>
                <button type="submit" className="btn btn-primary" disabled={pending || url.trim() === ''}>
                  {t(asks ? 'torrent.continue' : 'add.submit')}
                </button>
              </div>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
