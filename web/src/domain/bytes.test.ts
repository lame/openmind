import { expect, it } from 'vitest';
import { toBytes, toText } from './bytes.ts';

it('comes back the same, without the signs an address cannot hold', () => {
  const bytes = Uint8Array.from([251, 255, 190, 0, 1]);
  expect(toText(bytes.buffer)).toBe('-_--AAE');
  expect(toBytes('-_--AAE')).toEqual(bytes);
});
