import { createContext, useCallback, useContext, useId, useRef, useState, type ReactNode } from 'react';
import { flushSync } from 'react-dom';

import { t } from './i18n';

export interface Question {
  title: string;
  text: string;
  /** The button that says yes, named after what it does. */
  action: string;
  destructive?: boolean;
}

type Ask = (question: Question) => Promise<boolean>;

const ConfirmContext = createContext<Ask | null>(null);

/** Shows the questions of `useConfirm`, as GoonCave's ConfirmProvider does. It
 *  replaces `window.confirm`, which some browsers answer without showing. */
export function ConfirmProvider({ children }: { children: ReactNode }) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const answer = useRef<(yes: boolean) => void>(null);
  // It stays after the answer, so the panel fades out with its text.
  const [question, setQuestion] = useState<Question | null>(null);

  const ask = useCallback<Ask>((next) => {
    answer.current?.(false);
    flushSync(() => setQuestion(next));
    const panel = dialog.current;
    if (!panel) return Promise.resolve(false);
    panel.returnValue = '';
    if (!panel.open) panel.showModal();
    return new Promise((resolve) => {
      answer.current = resolve;
    });
  }, []);

  return (
    <ConfirmContext.Provider value={ask}>
      {children}
      <dialog
        ref={dialog}
        role="alertdialog"
        className="dl-confirm"
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-text`}
        onClick={(event) => event.target === event.currentTarget && event.currentTarget.close()}
        onClose={(event) => {
          answer.current?.(event.currentTarget.returnValue === 'yes');
          answer.current = null;
        }}
      >
        {question && (
          <div className="dl-confirm-body">
            <h2 id={`${id}-title`}>{question.title}</h2>
            <p id={`${id}-text`}>{question.text}</p>
            <div className="dl-confirm-actions">
              <button type="button" className={question.destructive ? 'btn btn-danger' : 'btn btn-primary'} onClick={() => dialog.current?.close('yes')}>
                {question.action}
              </button>
              <button type="button" className="btn btn-outline-light" onClick={() => dialog.current?.close()}>
                {t('action.cancel')}
              </button>
            </div>
          </div>
        )}
      </dialog>
    </ConfirmContext.Provider>
  );
}

/** Asks a yes or no question. Escape, Cancel and a tap outside answer no. */
export function useConfirm(): Ask {
  const ask = useContext(ConfirmContext);
  if (!ask) throw new Error('useConfirm must be used inside <ConfirmProvider>');
  return ask;
}
