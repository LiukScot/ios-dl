import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useRef, useState, type AnimationEvent, type FormEvent } from 'react';

import { api } from '../../lib/api';
import { t } from '../../lib/i18n';
import { DOWNLOADS_KEY } from './DownloadsPage';

/** The form the corner + button opens. Escape or a tap outside closes it.
 *  It rises from the bottom and sinks back before `onClose` unmounts it. */
export function AddSheet({ onClose }: { onClose: () => void }) {
  const [url, setUrl] = useState('');
  const [closing, setClosing] = useState(false);
  const close = useCallback(() => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) onClose();
    else setClosing(true);
  }, [onClose]);
  const field = useRef<HTMLInputElement>(null);
  // The page re-renders on every poll; the Escape handler reads the newest close without refocusing the field.
  const latestClose = useRef(close);
  latestClose.current = close;
  // A press that starts in the panel and ends on the backdrop (selecting the link) is not a tap outside.
  const pressedOutside = useRef(false);
  const client = useQueryClient();
  const add = useMutation({
    mutationFn: api.add,
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: DOWNLOADS_KEY });
      close();
    }
  });

  useEffect(() => {
    field.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') latestClose.current();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const closed = (event: AnimationEvent) => {
    if (event.animationName === 'dl-sheet-out') onClose();
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    add.mutate(url);
  };

  return (
    <div
      className="dl-sheet-backdrop"
      data-closing={closing || undefined}
      onPointerDown={(event) => {
        pressedOutside.current = event.target === event.currentTarget;
      }}
      onClick={(event) => pressedOutside.current && event.target === event.currentTarget && close()}
    >
      <form className="dl-sheet" role="dialog" aria-modal="true" aria-labelledby="add-title" onSubmit={submit} onAnimationEnd={closed}>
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
          onChange={(event) => setUrl(event.target.value)}
          required
        />
        {add.error && (
          <p className="dl-detail is-error" role="alert">
            {add.error.message}
          </p>
        )}
        <div className="dl-actions" style={{ justifyContent: 'flex-end', marginTop: '1rem' }}>
          <button type="button" className="btn btn-outline-light" onClick={close}>
            {t('action.cancel')}
          </button>
          <button type="submit" className="btn btn-primary" disabled={add.isPending || url.trim() === ''}>
            {t('add.submit')}
          </button>
        </div>
      </form>
    </div>
  );
}
