import { expect, it } from 'vitest';
import { made } from '../testing/flag-cases/generated.ts';
import { Deciding, type Decision, drawer } from './decide-flags.ts';

function said(decision: Decision | undefined): string {
  if (decision === undefined) {
    return '';
  }
  const { variation, place, isCompared } = decision;
  const where = place === null ? '' : (place.rule ?? 'otherwise');
  return `${variation} ${where}${isCompared ? '!' : ''}`;
}

it('decides like the server for every visitor, flag and moment', async () => {
  const { flags, segments, cases } = made;
  const draw = await drawer(made.draw_key);
  const keys = Object.keys(flags);
  const wrong: unknown[] = [];
  for (const { now, who, gives } of cases) {
    const deciding = new Deciding(who, { flags, segments, draw, now: new Date(now).getTime() });
    const wanted = gives.split(',');
    for (const [place, key] of keys.entries()) {
      const given = said(await deciding.decide(key));
      if (given !== wanted[place]) {
        wrong.push({ now, who, key, given, wanted: wanted[place] });
      }
    }
  }
  expect(wrong).toEqual([]);
  expect(cases.length * keys.length).toBeGreaterThan(5_000);
});
