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

it('ends its offer of a passkey before it asks for one', async () => {
  vi.stubGlobal('AuthenticatorAssertionResponse', Response);
  const asks: CredentialRequestOptions[] = [];
  const get = (asked: CredentialRequestOptions) => {
    asks.push(asked);
    return new Promise((_, refuse) => {
      asked.signal?.addEventListener('abort', () => {
        refuse(new DOMException('', 'AbortError'));
      });
      if (asked.mediation === undefined) {
        refuse(new DOMException('', 'NotAllowedError'));
      }
    });
  };
  vi.stubGlobal('PublicKeyCredential', Credential);
  vi.stubGlobal('navigator', { credentials: { get } });
  const { browser } = await import('./browser.ts');
  const ask = { challenge: 'AAAA', site: 'studio.example', credential_ids: [] };
  const { signal } = new AbortController();
  const offered = browser.passkeys.offer(ask, signal);
  expect(await browser.passkeys.use(ask)).toBeNull();
  expect(await offered).toBeNull();
  expect(asks.map(({ mediation }) => mediation)).toEqual(['conditional', undefined]);
});

it('offers nothing in a browser that cannot, and tells it nothing', async () => {
  vi.stubGlobal('PublicKeyCredential', Credential);
  const { browser } = await import('./browser.ts');
  expect(await browser.passkeys.canOffer()).toBe(false);
  await browser.passkeys.tellKept('studio.example', 'per_1', ['AQ']);
  const signalAllAcceptedCredentials = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal('PublicKeyCredential', {
    isConditionalMediationAvailable: () => Promise.resolve(true),
    signalAllAcceptedCredentials,
  });
  expect(await browser.passkeys.canOffer()).toBe(true);
  await browser.passkeys.tellKept('studio.example', 'per_1', ['AQ']);
  expect(signalAllAcceptedCredentials).toHaveBeenCalledWith({
    rpId: 'studio.example',
    userId: 'cGVyXzE',
    allAcceptedCredentialIds: ['AQ'],
  });
});

it('takes no photo where the code for it cannot be had', async () => {
  vi.doMock('./portrait.ts', () => {
    throw new Error('no connection');
  });
  const { browser } = await import('./browser.ts');
  expect(await browser.camera(document.createElement('video'), 'user', 'photo')).toBeNull();
  expect(await browser.portrait(new Blob())).toBeNull();
  expect(await browser.page(new Blob())).toBeNull();
  await browser.sketch(document.createElement('canvas'), new Blob());
  vi.doUnmock('./portrait.ts');
});
