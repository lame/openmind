import type { SourceFile } from './files.ts';

/**
 * Where an outside standard or service leaves no other choice. Why each is here:
 * docs/design/10-security-privacy.md, "Cryptography".
 */
const NO_CHOICE = new Set([
  'crates/core/Cargo.toml',
  'crates/app/Cargo.toml', // only for its tests
  'crates/core/src/passkey.rs',
  'crates/core/src/outside.rs',
  'crates/app/src/tests/passkeys.rs',
]);

/** Kinds of key that a quantum computer can work out from the public half. */
const RUST =
  /\b(?:p224|p256|p384|p521|k256|rsa|dsa|ecdsa|ecdh|elliptic_curve|ed25519|ed25519_dalek|ed448|x25519_dalek|curve25519_dalek|x448|crypto_box|ring|openssl)\b(?=::|\s+as\b)/;
const CARGO =
  /^\s*(?:[\w-]+\s*=.*package\s*=\s*")?(?:p224|p256|p384|p521|k256|rsa|dsa|ecdsa|ecdh|elliptic-curve|ed25519|ed25519-dalek|ed448|x25519-dalek|curve25519-dalek|x448|crypto_box|ring|openssl)\b(?=\s*=|\.|")/;
const SCRIPT =
  /['"`](?:RSASSA-PKCS1-v1_5|RSA-PSS|RSA-OAEP|RSA-SHA\d+|ECDSA|ECDH|Ed25519|Ed448|X25519|X448|rsa|rsa-pss|dsa|ec|ed25519|ed448|x25519|x448|[EPR]S(?:256|384|512)|EdDSA)['"`]/;

function pattern(path: string): RegExp | undefined {
  if (path.endsWith('.rs')) {
    return RUST;
  }
  if (path.endsWith('Cargo.toml')) {
    return CARGO;
  }
  return /\.[cm]?[jt]sx?$/.test(path) ? SCRIPT : undefined;
}

/** New code uses ML-KEM and ML-DSA for pairs of keys, and 256-bit keys for all else. */
export function weakCryptography(files: readonly SourceFile[]): string[] {
  return files
    .filter((file) => !NO_CHOICE.has(file.path))
    .flatMap((file) => {
      const weak = pattern(file.path);
      return file.text
        .split('\n')
        .flatMap((line, index) =>
          weak?.test(line) === true
            ? [`${file.path}:${index + 1}: a kind of key that a quantum computer can break`]
            : [],
        );
    });
}
