import { expect, it } from 'vitest';
import { draw } from './look.ts';
import { type BoxLook, readToBox } from './messages.ts';

const look: BoxLook = {
  text: '#222222',
  background: '#ffffff',
  accent: '#7a4b8a',
  fontSize: 16,
  corner: 8,
  font: 'serif',
  labels: 'inside',
};

it('knows what a page may say', () => {
  expect(readToBox({ v: 1, type: 'hello', more: 1 })).toEqual({ v: 1, type: 'hello' });
  expect(readToBox({ v: 1, type: 'language', language: 'es' })).toEqual({
    v: 1,
    type: 'language',
    language: 'es',
  });
  expect(readToBox({ v: 1, type: 'look', look: { ...look, text: '#ABCDEF', css: '*{}' } })).toEqual(
    { v: 1, type: 'look', look: { ...look, text: '#abcdef' } },
  );
});

it.each([
  null,
  'hello',
  { type: 'hello' },
  { v: 2, type: 'hello' },
  { v: 1, type: 'paid' },
  { v: 1, type: 'language', language: 7 },
  { v: 1, type: 'look' },
  { v: 1, type: 'look', look: { ...look, background: 'url(https://elsewhere.example)' } },
  { v: 1, type: 'look', look: { ...look, fontSize: 1 } },
  { v: 1, type: 'look', look: { ...look, corner: '8px' } },
  { v: 1, type: 'look', look: { ...look, font: 'Comic Sans' } },
  { v: 1, type: 'look', look: { ...look, labels: 'none' } },
])('does not hear %j', (said) => {
  expect(readToBox(said)).toBeUndefined();
});

it('draws a look for our part and for the form', () => {
  const drawn = draw(look);
  expect(drawn?.css).toMatchObject({
    'color-scheme': 'light',
    '--paper': '#ffffff',
    '--accent': '#7a4b8a',
    '--corner': '8px',
    'font-size': '16px',
  });
  expect(drawn?.form).toMatchObject({
    labels: 'floating',
    variables: { colorPrimary: '#7a4b8a', borderRadius: '8px', fontSizeBase: '16px' },
  });
  const dark = draw({ ...look, text: '#eeeeee', background: '#111111', labels: 'above' });
  expect(dark?.css['color-scheme']).toBe('dark');
  expect(dark?.form.labels).toBe('above');
});

it('never draws an amount that nobody can read', () => {
  expect(draw({ ...look, text: '#fefefe' })).toBeUndefined();
  // A button in the colour of the paper gets a shade that can be seen.
  expect(draw({ ...look, accent: '#ffffff' })?.css['--accent']).not.toBe('#ffffff');
});
