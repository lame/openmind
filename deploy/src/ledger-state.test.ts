import { expect, it } from 'vitest';
import { ledgerOf, ledgerWords } from './ledger-state.ts';

const well = {
  is_set: 'on',
  is_late: false,
  is_copy_late: false,
  proof: 'good',
  is_off: false,
  arrived_at: '2027-01-05T14:00:00Z',
  copied_at: '2027-01-04T08:00:00Z',
  proven_at: '2026-12-28T08:00:00Z',
};
const words = (change: Record<string, string | boolean | null>) =>
  ledgerWords(ledgerOf({ ...well, ...change }));

it('says nothing where there is none', () => {
  for (const nothing of [undefined, null, 7, {}, { is_set: 'maybe' }]) {
    expect(ledgerWords(ledgerOf(nothing))).toEqual([]);
  }
  expect(words({ is_set: 'off', arrived_at: null })).toEqual([]);
});

it('says how it stands and what to do', () => {
  expect(words({})).toEqual([
    {
      status: 'ok',
      text: 'Every change is copied to another company. The last came at 2027-01-05T14:00:00Z. The newest full copy there is from 2027-01-04T08:00:00Z.',
    },
  ]);
  expect(words({ copied_at: null })[0]?.status).toBe('look');
  expect(words({ arrived_at: null })[0]?.text).toContain('has just begun');
  for (const [change, part] of [
    [{ is_set: 'wrong', is_off: true }, "can't be right"],
    [{ is_set: 'off', is_off: true }, 'its settings are gone'],
    [{ is_late: true, is_copy_late: true }, 'do not reach'],
    [{ proof: 'wrong' }, 'known to be good is from 2026-12-28T08:00:00Z'],
    [{ proof: 'wrong', proven_at: null }, 'an unknown time'],
    [{ is_copy_late: true }, 'no new full copy'],
    [{ is_copy_late: true, copied_at: null }, 'nothing could be rebuilt'],
  ] as const) {
    const [said, ...more] = words(change);
    expect(more).toEqual([]);
    expect(said?.status).toBe('wrong');
    expect(said?.text).toContain(part);
  }
});
