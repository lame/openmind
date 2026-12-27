// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { mountPaymentBox, readFromBox } from './box.ts';
import type { BoxLook } from './box-messages.ts';

const AT = 'https://book.example.com';
const look: BoxLook = {
  text: '#222222',
  background: '#ffffff',
  accent: '#663399',
  fontSize: 16,
  corner: 8,
  font: 'sans',
  labels: 'above',
};

function mounted() {
  const on = vi.fn();
  // Outside of the document, so that nothing is loaded.
  const place = document.createElement('div');
  const box = mountPaymentBox(place, { url: `${AT}/pay/box#obt.1` }, { look, language: 'es', on });
  const frame = place.querySelector('iframe');
  if (frame === null) {
    throw new Error('no frame');
  }
  const told = vi.fn();
  const other = Object.assign(new EventTarget(), { postMessage: told });
  Object.defineProperty(frame, 'contentWindow', { value: other });
  const says = (data: unknown, origin = AT, source: unknown = other): void => {
    const message = new MessageEvent('message', { data, origin });
    Object.defineProperty(message, 'source', { value: source });
    window.dispatchEvent(message);
  };
  return { box, frame, on, says, told, place };
}

it('shows the box in a frame, greets it once it is loaded, and tells it the look', () => {
  const { frame, told, box } = mounted();
  expect([frame.src, frame.title, frame.allow]).toEqual([
    `${AT}/pay/box#obt.1`,
    'Payment',
    'payment',
  ]);
  box.language('en');
  expect(told).not.toHaveBeenCalled();
  frame.dispatchEvent(new Event('load'));
  expect(told.mock.calls).toEqual([
    [{ v: 1, type: 'hello' }, AT],
    [{ v: 1, type: 'look', look }, AT],
    [{ v: 1, type: 'language', language: 'en' }, AT],
  ]);
});

it('hears only the box, and keeps its height', () => {
  const { frame, says, on } = mounted();
  says({ v: 1, type: 'height', px: 420 });
  expect(frame.style.height).toBe('420px');
  says({ v: 1, type: 'look_now' }, 'https://elsewhere.example');
  says({ v: 1, type: 'look_now' }, AT, window);
  expect(on).not.toHaveBeenCalled();
  says({ v: 1, type: 'look_now' });
  expect(on.mock.calls).toEqual([[{ v: 1, type: 'look_now' }]]);
});

it('hears nothing more once it is taken away', () => {
  const { box, says, on, place } = mounted();
  box.remove();
  says({ v: 1, type: 'over' });
  expect(on).not.toHaveBeenCalled();
  expect(place.children.length).toBe(0);
});

it('leaves out what it does not know, as a later box may say more', () => {
  const url = `${AT}/pay/box#obt.1`;
  for (const said of [
    { v: 1, type: 'ready' },
    { v: 1, type: 'busy', busy: true },
    { v: 1, type: 'declined', tryAgain: false },
    { v: 1, type: 'continue_outside', url },
  ]) {
    expect(readFromBox(said)).toEqual(said);
  }
  const unknown = [
    null,
    'ready',
    { type: 'ready' },
    { v: 2, type: 'ready' },
    { v: 1, type: 'paid' },
    { v: 1, type: 'height', px: '1px;color:red' },
    { v: 1, type: 'busy' },
    { v: 1, type: 'declined' },
    { v: 1, type: 'continue_outside', url: null },
  ];
  expect(unknown.map(readFromBox)).toEqual(unknown.map(() => undefined));
});
