import { act } from 'react';
import { describe, expect, it } from 'vitest';

import { answer, button, question, render } from '../test/render';
import { useConfirm } from './confirm';

const answers: boolean[] = [];

function Asks() {
  const confirm = useConfirm();
  return (
    <button type="button" onClick={async () => answers.push(await confirm({ title: 'Delete it?', text: 'For good.', action: 'Delete' }))}>
      Ask
    </button>
  );
}

describe('useConfirm', () => {
  it('says yes only with its button, also after an earlier yes', async () => {
    answers.length = 0;
    await render(<Asks />);
    const ask = () => act(() => button('Ask').click());
    const panel = () => document.querySelector('dialog')!;
    ask();
    expect(question()).toContain('Delete it?For good.');
    await answer(true);
    expect(question()).toBeNull();
    ask();
    await answer(false);
    // Escape closes the dialog by itself, with no button.
    ask();
    await act(async () => panel().close());
    ask();
    await act(async () => panel().click());
    expect(answers).toEqual([true, false, false, false]);
  });

  it('stays open on a tap on its text', async () => {
    await render(<Asks />);
    act(() => button('Ask').click());
    act(() => document.querySelector<HTMLElement>('dialog h2')!.click());
    expect(question()).not.toBeNull();
  });
});
