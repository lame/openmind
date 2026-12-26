import { describe, expect, it } from 'vitest';
import { weakCryptography } from './cryptography.ts';

const check = (path: string, text: string) =>
  weakCryptography([{ path, bytes: text.length, text }]);

const quoted = (name: string) => `"${name}"`;

describe('check-cryptography', () => {
  it('refuses a key that a quantum computer can break, and says where and which', () => {
    expect(check('crates/api/src/a.rs', 'use sha2::Sha256;\nuse p256::ecdsa::SigningKey;')).toEqual(
      ['crates/api/src/a.rs:2: a quantum computer can break p256'],
    );
    for (const line of ['use rsa;', 'use rsa as r;', `subtle(${quoted('RSA-OAEP')})`]) {
      expect(check('crates/api/src/a.rs', line), line).toHaveLength(1);
    }
    for (const name of 'ECDSA ecdsa RSA-OAEP ed25519 ES256'.split(' ')) {
      expect(check('web/src/a.ts', `sign(${quoted(name)})`), name).toHaveLength(1);
    }
    for (const name of ['createECDH(x)', 'createSign(x)', quoted('@noble/curves/p256')]) {
      expect(check('web/src/a.ts', name), name).toHaveLength(1);
    }
  });

  it('refuses a package for one, however it was asked for', () => {
    for (const name of ['ed25519-dalek', 'x25519', 'ring', 'k256', 'jsonwebtoken']) {
      expect(check('Cargo.lock', `name = ${quoted(name)}`), name).toHaveLength(1);
    }
    expect(check('package.json', `${quoted('elliptic')}: "6.6.1"`)).toHaveLength(1);
  });

  it('lets the standard pass, and words that only look alike', () => {
    expect(check('crates/core/src/a.rs', 'use ml_dsa::MlDsa87; use sha2::Sha256;')).toEqual([]);
    expect(check('crates/core/src/a.rs', 'let n = ring as i64; universal::<u8>()')).toEqual([]);
    expect(check('Cargo.lock', 'name = "ml-dsa"\nname = "string"')).toEqual([]);
    expect(check('web/src/a.ts', "sign('ML-DSA-87', 'AES-GCM', 'HMAC')")).toEqual([]);
    expect(check('docs/a.md', 'use p256::ecdsa;')).toEqual([]);
  });

  it('allows only the kinds that a standard asks for in a place', () => {
    const passkey = (line: string) => check('crates/core/src/passkey.rs', line);
    expect(passkey('use p256::ecdsa;')).toEqual([]);
    expect(passkey(`sign(${quoted('Ed25519')})`)).toHaveLength(1);
    expect(check('crates/core/src/outside.rs', 'use rsa::PublicKey;')).toHaveLength(1);
  });
});
