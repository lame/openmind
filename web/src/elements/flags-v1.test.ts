// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const NAMES = ['openmind-visitor', 'openmind-flags'];
const asked: URL[] = [];

beforeEach(() => {
  vi.resetModules();
  asked.length = 0;
  vi.stubGlobal('fetch', (address: string) => {
    asked.push(new URL(address, 'https://book.example.com'));
    return Promise.resolve(Response.json({ flags: { menu: { variation: 'new', value: 'x' } } }));
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

const kept = () => NAMES.map((name) => window.localStorage.getItem(name) !== null);

it('remembers a visitor on the next page, also without https', async () => {
  vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto) });
  const { rememberVisitor } = await import('./flags-v1.ts');
  const visitor = rememberVisitor();
  expect(visitor).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  expect(rememberVisitor()).toBe(visitor);
});

it('has no visitor where the browser keeps nothing', async () => {
  vi.stubGlobal('localStorage', {
    getItem: () => null,
    setItem: () => {
      throw new Error('refused');
    },
  });
  const { rememberVisitor } = await import('./flags-v1.ts');
  expect(rememberVisitor()).toBeUndefined();
});

it.each(['this page', 'another page'])('forgets a visitor for good on %s', async (where) => {
  const { forgetVisitor, openFlags, rememberVisitor } = await import('./flags-v1.ts');
  const flags = openFlags({ flags: ['menu'], visitor: rememberVisitor() });
  await flags.ready;
  expect(kept()).toEqual([true, true]);
  if (where === 'this page') {
    forgetVisitor();
  } else {
    window.localStorage.clear();
    window.dispatchEvent(new StorageEvent('storage', { key: 'openmind-visitor', newValue: null }));
  }
  await vi.waitFor(() => {
    expect(asked).toHaveLength(2);
  });
  await flags.change({});
  expect(asked.slice(1).some(({ searchParams }) => searchParams.has('visitor'))).toBe(false);
  expect(kept()).toEqual([false, false]);
  flags.close();
});
