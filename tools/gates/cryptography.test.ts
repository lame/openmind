import { describe, expect, it } from 'vitest';
import { weakCryptography } from './cryptography.ts';

const check = (path: string, text: string) =>
  weakCryptography([{ path, bytes: text.length, text }]);

// Joined here, so this file does not hold what it looks for.
const quoted = (name: string) => ["'", name, "'"].join('');

describe('check-cryptography', () => {
  it('refuses keys that a quantum computer can break, and says where', () => {
    expect(
      check('crates/core/src/new.rs', 'use sha2::Sha256;\nuse p256::ecdsa::SigningKey;'),
    ).toEqual(['crates/core/src/new.rs:2: a kind of key that a quantum computer can break']);
    for (const line of [
      'use ed25519_dalek::SigningKey;',
      'use rsa as r;',
      'let k = x25519_dalek::x();',
    ]) {
      expect(check('crates/api/src/a.rs', line), line).toHaveLength(1);
    }
    for (const line of [
      'rsa = "0.10"',
      'p384 = { version = "0.14" }',
      'k = { package = "ring", version = "1" }',
    ]) {
      expect(check('crates/api/Cargo.toml', line), line).toHaveLength(1);
    }
    for (const name of 'ECDSA RSA-OAEP ed25519 ES256'.split(' ')) {
      expect(check('web/src/a.ts', `sign(${quoted(name)})`), name).toHaveLength(1);
    }
  });

  it('lets the standard pass, and words that only look alike', () => {
    expect(check('crates/core/src/a.rs', 'use ml_dsa::MlDsa87; use sha2::Sha256;')).toEqual([]);
    expect(check('crates/core/src/a.rs', '// a ring; universal::<u8>()')).toEqual([]);
    expect(check('Cargo.toml', 'ml-dsa = "0.1.3"\nstring = "1"')).toEqual([]);
    expect(check('web/src/a.ts', "sign('ML-DSA-87', 'AES-GCM', 'HMAC')")).toEqual([]);
    expect(check('docs/a.md', 'use p256::ecdsa;')).toEqual([]);
  });

  it('leaves the places alone where a standard gives no choice', () => {
    expect(check('crates/core/src/passkey.rs', 'use p256::ecdsa;')).toEqual([]);
  });
});
