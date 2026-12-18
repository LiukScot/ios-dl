import { act } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { download } from '../../test/download';
import { render, serve, settle } from '../../test/render';
import { AddSheet } from './AddSheet';

const backdrop = () => document.querySelector<HTMLElement>('.dl-sheet-backdrop')!;
const press = (target: Element) => target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
const click = (target: Element) => target.dispatchEvent(new MouseEvent('click', { bubbles: true }));

describe('AddSheet', () => {
  it('leaves the focus where the user put it when the page re-renders', async () => {
    const sheet = await render(<AddSheet onClose={() => {}} />);
    const cancel = [...document.querySelectorAll('button')].find((button) => button.type === 'button')!;
    cancel.focus();
    // The page passes a new onClose on every poll.
    await sheet.rerender(<AddSheet onClose={() => {}} />);
    expect(document.activeElement).toBe(cancel);
  });

  it('stays open when a selection dragged out of the panel ends on the backdrop', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => {
      press(document.querySelector('#add-url')!);
      click(backdrop());
    });
    expect(backdrop().dataset.closing).toBeUndefined();
  });

  it('closes on a tap outside the panel', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => {
      press(backdrop());
      click(backdrop());
    });
    expect(backdrop().dataset.closing).toBe('true');
  });

  it('sends the link, then unmounts once the panel has slid away', async () => {
    const fetch = serve({ 'POST /api/downloads': { body: download() }, 'GET /api/downloads': { body: [] } });
    const onClose = vi.fn();
    await render(<AddSheet onClose={onClose} />);
    const field = document.querySelector<HTMLInputElement>('#add-url')!;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(field, 'https://ex.ample/v');
      field.dispatchEvent(new Event('input', { bubbles: true }));
    });
    act(() => document.querySelector('form')!.requestSubmit());
    await settle();
    expect(fetch).toHaveBeenCalledWith('/api/downloads', expect.objectContaining({ body: JSON.stringify({ url: 'https://ex.ample/v' }) }));
    expect(backdrop().dataset.closing).toBe('true');
    expect(onClose).not.toHaveBeenCalled();
    act(() => document.querySelector('form')!.dispatchEvent(new AnimationEvent('animationend', { animationName: 'dl-sheet-out', bubbles: true })));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it('closes on Escape', async () => {
    await render(<AddSheet onClose={vi.fn()} />);
    act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
    expect(backdrop().dataset.closing).toBe('true');
  });
});
