import type { SourceFile } from './files.ts';

/**
 * Where an outside standard or service leaves no other choice, and for which kinds of key. Why each
 * is here: docs/design/10-security-privacy.md, "Cryptography".
 */
const NO_CHOICE: Readonly<Record<string, readonly string[]>> = {
  'Cargo.lock': ['p256', 'ecdsa', 'elliptic-curve', 'rsa', 'sha1', 'md-5'],
  'crates/core/src/passkey.rs': ['p256', 'rsa'],
  'crates/core/src/outside.rs': ['p256', 'es256'],
  'crates/app/src/tests/passkeys.rs': ['p256'],
  // Authenticator apps know no other.
  'crates/core/src/totp.rs': ['sha1'],
  'tests/worker/studio.ts': ['sha1'],
  // Mailchimp names a member by the MD5 of the address. It protects nothing.
  'crates/adapters/src/mailchimp.rs': ['md5'],
  'crates/testkit/src/mailchimp.rs': ['md5'],
  // They ask for the new exchange and nothing else, to see whether it is there.
  'deploy/src/key-exchange.ts': ['ecdhcurve', 'default_max_version'],
  'deploy/src/key-exchange.test.ts': ['ecdhcurve', 'maxversion', 'x25519'],
  'packages/cli/src/real.ts': ['ecdhcurve', 'default_max_version'],
  // They name what an old browser uses, to see that it is refused.
  'crates/core/src/connection.rs': ['x25519'],
  'tests/worker/managed.test.ts': ['x25519'],
  'tests/worker/older-browser.test.ts': ['x25519'],
};

/** They name what they look for. */
const ITSELF = new Set(['tools/gates/cryptography.ts', 'tools/gates/cryptography.test.ts']);

/** Packages for keys that a quantum computer can work out from the public half. */
const CRATE =
  /^name = "(p192|p224|p256|p384|p521|k256|secp256k1|rsa|dsa|ecdsa|elliptic-curve|(?:ed|x|curve)25519.*|ed448.*|x448|crypto_box|ring|aws-lc-rs|openssl|boring|jsonwebtoken|sha-?1|md-?5|des|rc4)"$/;
/** Those that `Cargo.lock` may hold, where the code uses them. */
const RUST = /\b(p256|ecdsa|elliptic_curve|rsa|sha1|md5)(?:::|[;,}]|\s+as\b)/;
/** Settings that could take the new exchange of keys away from a connection, or its proof. */
const CONNECTION =
  /\b(ecdhCurve|DEFAULT_ECDH_CURVE|maxVersion|DEFAULT_MAX_VERSION|secureProtocol|rejectUnauthorized|namedCurve|NODE_TLS_REJECT_UNAUTHORIZED|tls-(?:max|min)-v1\.[0-2])\b|\bminVersion: ['"](TLSv1(?:\.[01])?)['"]/;
/** Node calls a pair of keys on an elliptic curve only so. */
const PAIR = /\bgenerateKeyPair(?:Sync)?\(\s*['"](ec|dh)['"]/;
/** Half the length that we ask for. */
const SHORT = /\b(Aes128\w*|aes-128-\w+|length: 128)\b/i;
/** As WebCrypto, Node and signed tokens call them. */
const NAME =
  /['"`](RSASSA-PKCS1-v1_5|RSA(?:-PSS|-OAEP|-SHA\d+)?|DSA|ECDSA|ECDH|Ed25519|Ed448|X25519|X448|[EPR]S(?:256|384|512)|EdDSA|SHA-?1|MD5)['"`]/i;
const SCRIPT =
  /\b(createSign|createVerify|createECDH|createDiffieHellman|getDiffieHellman)\(|['"](@noble\/(?:curves|secp256k1|ed25519)|elliptic|node-rsa|node-forge|tweetnacl|jose|jsonwebtoken)(?:\/[^'"]*)?['"]/;

function patterns(path: string): readonly RegExp[] {
  if (path === 'Cargo.lock') {
    return [CRATE];
  }
  if (path.endsWith('.rs')) {
    return [RUST, NAME, SHORT];
  }
  if (/(^|\/)package\.json$/.test(path)) {
    return [SCRIPT, CONNECTION];
  }
  if (/\.(ya?ml|jsonc|sh)$/.test(path)) {
    return [CONNECTION];
  }
  return /\.([cm]?[jt]sx?|html)$/.test(path) ? [SCRIPT, NAME, SHORT, PAIR, CONNECTION] : [];
}

/** The kinds that a line names. */
function kinds(line: string, all: readonly RegExp[]): string[] {
  return all
    .flatMap((pattern) => pattern.exec(line)?.slice(1) ?? [])
    .filter(Boolean)
    .map((kind) => kind.toLowerCase());
}

/**
 * New code uses ML-KEM and ML-DSA for pairs of keys, 256-bit keys for all else, and leaves the
 * exchange of keys to HTTPS as it is. This knows the usual names of what goes against that, so it
 * stops a slip and proves nothing.
 */
export function weakCryptography(files: readonly SourceFile[]): string[] {
  const others = files.filter((file) => !ITSELF.has(file.path));
  return others.flatMap((file) => {
    const all = patterns(file.path);
    const allowed = NO_CHOICE[file.path] ?? [];
    return file.text.split('\n').flatMap((line, index) =>
      kinds(line, all)
        .filter((kind) => !allowed.includes(kind))
        .map(
          (kind) =>
            `${file.path}:${index + 1}: ${kind} is outside the standard (docs/design/10-security-privacy.md)`,
        ),
    );
  });
}
