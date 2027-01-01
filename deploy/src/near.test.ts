import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { isRegion, REGIONS } from './near.ts';

it('offers the regions that the Worker takes, and no others', () => {
  const rules = readFileSync(new URL('../../crates/api/src/settings.rs', import.meta.url), 'utf8');
  const list = /const REGIONS: [^=]*= \[([^\]]*)\]/u.exec(rules)?.[1] ?? '';
  const taken = [...list.matchAll(/"([a-z-]+)"/gu)].map(([, region]) => region);
  expect(taken.toSorted()).toEqual(Object.keys(REGIONS).toSorted());
  expect(isRegion('enam')).toBe(true);
  expect(isRegion('toString')).toBe(false);
});
