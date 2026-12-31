import { isFields, parseJson } from '../json.ts';
import type { TrustedKey } from '../signature.ts';
import { Stopped } from '../stopped.ts';
import type { Files } from '../tar.ts';
import { decode } from './options.ts';

/** The key that a copied repository trusts to sign its releases. */
export function readReleaseKey(files: Files): TrustedKey {
  const bytes = files.get('openmind/release-key.json');
  if (bytes === undefined) {
    throw new Stopped(
      'This folder has no openmind/release-key.json, so the release cannot be checked. Restore that file and try again.',
    );
  }
  const parsed = parseJson(decode(bytes, 'openmind/release-key.json'));
  if (!isFields(parsed)) {
    throw new Stopped(
      'openmind/release-key.json is not a JSON object. Restore it from the repository.',
    );
  }
  const name = parsed['name'];
  const publicKey = parsed['public_key'];
  if (
    typeof name !== 'string' ||
    name === '' ||
    typeof publicKey !== 'string' ||
    publicKey === ''
  ) {
    throw new Stopped(
      'openmind/release-key.json needs a name and a public_key. Restore it from the repository.',
    );
  }
  return { name, public_key: publicKey };
}
