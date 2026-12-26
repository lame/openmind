import { expect, it } from 'vitest';
import { type Info, inAddress, inForce, type Place, placeIn } from './variable-place.ts';

const value = (place: Place, text: string) => ({
  place,
  value: text,
  works: true,
  changed_at: '2027-01-01T12:00:00Z',
  changed_by: 'Ana Diaz',
});
const one = { of: 'deployment', name: 'pr-12' } as const;
const info: Info = {
  name: 'EMAIL_FROM',
  is_secret: false,
  given: { value: 'given@example.com' },
  values: [],
};

it('keeps the place in the address, also of a test deployment called "test"', () => {
  for (const place of [{ of: 'live' }, { of: 'test' }, one, { ...one, name: 'test' }] as const) {
    expect(placeIn(inAddress(place).for)).toEqual(place);
  }
  for (const text of ['somewhere', 'test/', 'test/PR 12', 'test/-a', 'test/a.b']) {
    expect(placeIn(text), text).toEqual({ of: 'live' });
  }
});

it('never shows for tests what is live', () => {
  const live = { ...info, values: [value({ of: 'live' }, 'live@example.com')] };
  expect(inForce(live, { of: 'live' }).from).toBe('here');
  expect(inForce(live, { of: 'test' })).toEqual({ from: 'nowhere' });
  expect(inForce(live, one)).toEqual({ from: 'nowhere' });
});

it('looks for a value here, then in all tests', () => {
  const tests = value({ of: 'test' }, 'test@example.com');
  expect(inForce({ ...info, values: [tests] }, one)).toEqual({ from: 'tests', value: tests });
  const own = value(one, 'own@example.com');
  expect(inForce({ ...info, values: [tests, own] }, one)).toEqual({ from: 'here', value: own });
  expect(inForce(info, { of: 'live' })).toEqual({ from: 'cloudflare', text: 'given@example.com' });
});
