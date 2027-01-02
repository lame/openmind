import { createHash } from 'node:crypto';
import { expect, it } from 'vitest';
import { isPublicKey } from './signature.ts';
import { TRUSTED_KEYS } from './trusted-keys.ts';

// With one wrong character an installer refuses every release. Nobody would see it in a line this long.
it('trusts exactly the key that its owner made', () => {
  const seen = TRUSTED_KEYS.map(({ name, public_key }) => ({
    name,
    is_whole: isPublicKey(public_key),
    sha256: createHash('sha256').update(public_key).digest('hex'),
  }));
  expect(seen).toEqual([
    {
      name: 'openmind-2027',
      is_whole: true,
      sha256: '8f6ffb6c3d3604722ec6562256d08f98a5d1e7796dcb9479e384cdf507a774eb',
    },
  ]);
});
