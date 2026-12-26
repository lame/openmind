// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../api/client.ts';

const bytes = (...all: number[]) => new Uint8Array(all).buffer;

class Response {
  readonly clientDataJSON = bytes(1);
  readonly #key: ArrayBuffer | null;
  constructor(key: ArrayBuffer | null) {
    this.#key = key;
  }
  getAuthenticatorData() {
    return bytes(2);
  }
  getPublicKey() {
    return this.#key;
  }
}

class Credential {
  readonly response: Response;
  constructor(key: ArrayBuffer | null) {
    this.response = new Response(key);
  }
}

const started: Schemas['PasskeyStarted'] = {
  challenge_id: 'cha_1',
  challenge: 'AAAA',
  site: 'studio.example',
  company_name: 'Harbour Yoga',
  person_id: 'per_1',
  account: 'ana@example.com',
  person_name: 'Ana Diaz',
  algorithms: [-50, -7],
  credential_ids: [],
};

afterEach(() => {
  vi.unstubAllGlobals();
});

it.each([
  ['the key as the browser gives it', bytes(3), 'Aw'],
  ['no key if the browser does not know its kind, and still the passkey', null, null],
])('sends %s', async (_, key, sent) => {
  const create = vi.fn<(asked: CredentialCreationOptions) => Promise<Credential>>();
  create.mockResolvedValue(new Credential(key));
  vi.stubGlobal('PublicKeyCredential', Credential);
  vi.stubGlobal('AuthenticatorAttestationResponse', Response);
  vi.stubGlobal('navigator', { credentials: { create } });
  const { browser } = await import('./browser.ts');
  expect(await browser.passkeys.make(started)).toEqual({
    client_data: 'AQ',
    authenticator_data: 'Ag',
    public_key: sent,
  });
  expect(create.mock.calls[0]?.[0].publicKey?.pubKeyCredParams).toEqual([
    { type: 'public-key', alg: -50 },
    { type: 'public-key', alg: -7 },
  ]);
});
