// @vitest-environment happy-dom
import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { minutesOf } from '../../domain/day-grid.ts';
import { tuesday } from '../../testing/harbour-week.ts';
import { type Held, makeStore, spotOf, useHeld, useHeldPart } from './held.ts';

afterEach(cleanup);

const held = (by: 'pointer' | 'keys'): Held => {
  const spot = spotOf(tuesday);
  return {
    id: tuesday.session_id,
    session: tuesday,
    from: spot,
    to: spot,
    by,
    clash: undefined,
    stage: 'held',
  };
};

it('reads where a session stands as a spot', () => {
  expect(spotOf(tuesday)).toEqual({
    day: '2027-01-05',
    start: minutesOf('09:30'),
    minutes: 60,
    who: 'per_2',
    room: 'rom_1',
  });
});

it('keeps a part that stays the same from drawing again', () => {
  const store = makeStore<Held | undefined>(held('pointer'));
  let drawings = 0;
  const { result } = renderHook(() => {
    drawings += 1;
    return useHeldPart(store, (one) => one?.by);
  });
  expect(result.current).toBe('pointer');
  expect(drawings).toBe(1);
  act(() => {
    store.set({ ...held('pointer'), to: { ...spotOf(tuesday), start: minutesOf('10:00') } });
  });
  expect(drawings).toBe(1);
  act(() => {
    store.set(held('keys'));
  });
  expect(result.current).toBe('keys');
  expect(drawings).toBe(2);
});

it('gives the whole thing to whoever asks for all of it, and tells after a change', () => {
  const store = makeStore<Held | undefined>(held('pointer'));
  let drawings = 0;
  const { result } = renderHook(() => {
    drawings += 1;
    return useHeld(store);
  });
  expect(result.current?.by).toBe('pointer');
  act(() => {
    store.set(held('keys'));
  });
  expect(result.current?.by).toBe('keys');
  expect(drawings).toBe(2);
});

it('does not tell twice for the same value', () => {
  const store = makeStore(1);
  let told = 0;
  const stop = store.subscribe(() => {
    told += 1;
  });
  store.set(2);
  store.set(2);
  stop();
  store.set(3);
  expect(store.get()).toBe(3);
  expect(told).toBe(1);
});
