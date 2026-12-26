import type { Schemas } from '../api/client.ts';
import { toBytes, toText } from '../domain/bytes.ts';
import { cardForm } from './card-form.ts';
import { listen } from './listen.ts';
import type { Kept, NewPasskey, Platform } from './platform.ts';
import { saveCode } from './save-code.ts';
import { saveText } from './save-file.ts';
import { shrink } from './shrink.ts';

const known = (ids: readonly string[]): PublicKeyCredentialDescriptor[] =>
  ids.map((id) => ({ type: 'public-key', id: toBytes(id) }));

/** `null` for a person who closed it. The browser does not tell that apart from having none. */
async function asked(credential: Promise<Credential | null>): Promise<PublicKeyCredential | null> {
  try {
    const given = await credential;
    return given instanceof PublicKeyCredential ? given : null;
  } catch {
    return null;
  }
}

async function use(ask: Schemas['PasskeyAsk']): Promise<Schemas['PasskeyProof'] | null> {
  const given = await asked(
    navigator.credentials.get({
      publicKey: {
        challenge: toBytes(ask.challenge),
        rpId: ask.site,
        allowCredentials: known(ask.credential_ids),
        userVerification: 'required',
      },
    }),
  );
  if (!(given?.response instanceof AuthenticatorAssertionResponse)) {
    return null;
  }
  return {
    credential_id: toText(given.rawId),
    client_data: toText(given.response.clientDataJSON),
    authenticator_data: toText(given.response.authenticatorData),
    signature: toText(given.response.signature),
  };
}

async function make(started: Schemas['PasskeyStarted']): Promise<NewPasskey | null> {
  const given = await asked(
    navigator.credentials.create({
      publicKey: {
        challenge: toBytes(started.challenge),
        rp: { id: started.site, name: started.company_name },
        user: {
          id: new TextEncoder().encode(started.person_id),
          name: started.account,
          displayName: started.person_name,
        },
        pubKeyCredParams: started.algorithms.map((alg) => ({ type: 'public-key', alg })),
        excludeCredentials: known(started.credential_ids),
        authenticatorSelection: { residentKey: 'required', userVerification: 'required' },
        attestation: 'none',
      },
    }),
  );
  if (!(given?.response instanceof AuthenticatorAttestationResponse)) {
    return null;
  }
  const key = given.response.getPublicKey();
  return {
    client_data: toText(given.response.clientDataJSON),
    authenticator_data: toText(given.response.getAuthenticatorData()),
    // A browser that does not know this kind of key gives none. The server then reads it itself.
    public_key: key === null ? null : toText(key),
  };
}

// eslint-disable-next-line no-restricted-syntax -- the one place where chance comes in
const chance = () => Math.random();

async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // The browser asked, and the person said no.
    return false;
  }
}

// A browser may refuse to keep anything. What is kept only makes things easier, so nothing stops then.
const kept: Kept = {
  put: (name, text) => {
    try {
      sessionStorage.setItem(name, text);
    } catch {
      // It is not kept.
    }
  },
  take: (name) => {
    try {
      const text = sessionStorage.getItem(name);
      sessionStorage.removeItem(name);
      return text;
    } catch {
      return null;
    }
  },
};

export const browser: Platform = {
  copy,
  cardForm,
  passkeys: { works: 'PublicKeyCredential' in window, use, make },
  kept,
  origin: window.location.origin,
  leave: (address) => {
    window.location.assign(address);
  },
  listen: (onChange) => listen(onChange, chance),
  chance,
  shrink,
  saveCode,
  saveText,
  // eslint-disable-next-line no-restricted-syntax -- the one place where the time comes in
  now: () => new Date(),
  timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
};
