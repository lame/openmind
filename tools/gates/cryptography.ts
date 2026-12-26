import type { SourceFile } from './files.ts';

/**
 * Where an outside standard or service leaves no other choice, and for which kinds of key. Why each
 * is here: docs/design/10-security-privacy.md, "Cryptography".
 */
const NO_CHOICE: Readonly<Record<string, readonly string[]>> = {
  'Cargo.lock': ['p256', 'ecdsa', 'elliptic-curve', 'rsa'],
  'crates/core/src/passkey.rs': ['p256', 'rsa'],
  'crates/core/src/outside.rs': ['p256', 'es256'],
  'crates/app/src/tests/passkeys.rs': ['p256'],
};

/** They name what they look for. */
const ITSELF = new Set(['tools/gates/cryptography.ts', 'tools/gates/cryptography.test.ts']);

/** Packages for keys that a quantum computer can work out from the public half. */
const CRATE =
  /^name = "(p192|p224|p256|p384|p521|k256|secp256k1|rsa|dsa|ecdsa|elliptic-curve|(?:ed|x|curve)25519.*|ed448.*|x448|crypto_box|ring|aws-lc-rs|openssl|boring|jsonwebtoken)"$/;
/** Those that `Cargo.lock` may hold, where the code uses them. */
const RUST = /\b(p256|ecdsa|elliptic_curve|rsa)(?:::|;|\s+as\b)/;
/** As WebCrypto, Node and signed tokens call them. */
const NAME =
  /['"`](RSASSA-PKCS1-v1_5|RSA(?:-PSS|-OAEP|-SHA\d+)?|DSA|ECDSA|ECDH|Ed25519|Ed448|X25519|X448|[EPR]S(?:256|384|512)|EdDSA)['"`]/i;
const SCRIPT =
  /\b(createSign|createVerify|createECDH|createDiffieHellman|getDiffieHellman)\(|['"](@noble\/(?:curves|secp256k1|ed25519)|elliptic|node-rsa|node-forge|tweetnacl|jose|jsonwebtoken)(?:\/[^'"]*)?['"]/;

function patterns(path: string): readonly RegExp[] {
  if (path === 'Cargo.lock') {
    return [CRATE];
  }
  if (path.endsWith('.rs')) {
    return [RUST, NAME];
  }
  if (path === 'package.json') {
    return [SCRIPT];
  }
  return /\.[cm]?[jt]sx?$/.test(path) ? [SCRIPT, NAME] : [];
}

/** The kinds that a line names. */
function kinds(line: string, all: readonly RegExp[]): string[] {
  return all
    .flatMap((pattern) => pattern.exec(line)?.slice(1) ?? [])
    .filter(Boolean)
    .map((kind) => kind.toLowerCase());
}

/**
 * New code uses ML-KEM and ML-DSA for pairs of keys, and 256-bit keys for all else. This knows the
 * usual names of the older kinds, so it stops a slip and proves nothing.
 */
export function weakCryptography(files: readonly SourceFile[]): string[] {
  const others = files.filter((file) => !ITSELF.has(file.path));
  return others.flatMap((file) => {
    const all = patterns(file.path);
    const allowed = NO_CHOICE[file.path] ?? [];
    return file.text.split('\n').flatMap((line, index) =>
      kinds(line, all)
        .filter((kind) => !allowed.includes(kind))
        .map((kind) => `${file.path}:${index + 1}: a quantum computer can break ${kind}`),
    );
  });
}
