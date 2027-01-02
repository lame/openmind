import type { Schemas } from '../api/client.ts';
import { toBytes, toText } from '../domain/bytes.ts';
import { cardForm } from './card-form.ts';
import { listen } from './listen.ts';
import type { Kept, NewPasskey, Platform } from './platform.ts';
import { saveCode } from './save-code.ts';
import { saveFile, saveText } from './save-file.ts';
import { shrink } from './shrink.ts';

/** Its length only helps, so a file that says nothing holds nobody up. */
const LONGEST_LOOK = 10_000;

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

const wanted = (ask: Schemas['PasskeyAsk']): PublicKeyCredentialRequestOptions => ({
  challenge: toBytes(ask.challenge),
  rpId: ask.site,
  allowCredentials: known(ask.credential_ids),
  userVerification: 'required',
});

/** A browser has one question for a passkey at a time. So an offer ends when something else asks. */
let offered = new AbortController();
function endOffer(): AbortController {
  offered.abort();
  offered = new AbortController();
  return offered;
}

async function use(ask: Schemas['PasskeyAsk']): Promise<Schemas['PasskeyProof'] | null> {
  endOffer();
  return proofOf(await asked(navigator.credentials.get({ publicKey: wanted(ask) })));
}

async function canOffer(): Promise<boolean> {
  try {
    return (
      'PublicKeyCredential' in window &&
      'isConditionalMediationAvailable' in PublicKeyCredential &&
      (await PublicKeyCredential.isConditionalMediationAvailable())
    );
  } catch {
    return false;
  }
}

async function offer(
  ask: Schemas['PasskeyAsk'],
  until: AbortSignal,
): Promise<Schemas['PasskeyProof'] | null> {
  const own = endOffer();
  const end = () => {
    own.abort();
  };
  until.addEventListener('abort', end);
  const given = navigator.credentials.get({
    publicKey: wanted(ask),
    mediation: 'conditional',
    signal: own.signal,
  });
  const passkey = await asked(given);
  until.removeEventListener('abort', end);
  return proofOf(passkey);
}

async function tellKept(site: string, personId: string, ids: readonly string[]): Promise<void> {
  if (!('PublicKeyCredential' in window && 'signalAllAcceptedCredentials' in PublicKeyCredential)) {
    return;
  }
  try {
    await PublicKeyCredential.signalAllAcceptedCredentials({
      rpId: site,
      userId: toText(new TextEncoder().encode(personId).buffer),
      allAcceptedCredentialIds: [...ids],
    });
  } catch {
    // It only keeps the list of the device tidy. A removed passkey opens nothing in any case.
  }
}

function proofOf(given: PublicKeyCredential | null): Schemas['PasskeyProof'] | null {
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
  endOffer();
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
        pubKeyCredParams: started.algorithms.map((alg) => ({
          type: 'public-key',
          alg,
        })),
        excludeCredentials: known(started.credential_ids),
        authenticatorSelection: {
          residentKey: 'required',
          userVerification: 'required',
        },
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

const lasting: Platform['lasting'] = {
  read: (name) => {
    try {
      return window.localStorage.getItem(name);
    } catch {
      return null;
    }
  },
  put: (name, text) => {
    try {
      window.localStorage.setItem(name, text);
    } catch {
      // It is not kept.
    }
  },
  drop: (name) => {
    try {
      window.localStorage.removeItem(name);
    } catch {
      // Then nothing was kept either.
    }
  },
};

const lengthOf = (video: Blob): Promise<number | null> =>
  new Promise((resolve) => {
    const player = document.createElement('video');
    const address = URL.createObjectURL(video);
    const end = (seconds: number | null) => {
      clearTimeout(timer);
      URL.revokeObjectURL(address);
      resolve(seconds);
    };
    const timer = setTimeout(end, LONGEST_LOOK, null);
    player.preload = 'metadata';
    player.onloadedmetadata = () => {
      end(Number.isFinite(player.duration) ? player.duration : null);
    };
    player.onerror = () => {
      end(null);
    };
    player.src = address;
  });

function holdPage(): () => void {
  const ask = (event: BeforeUnloadEvent) => {
    event.preventDefault();
  };
  window.addEventListener('beforeunload', ask);
  return () => {
    window.removeEventListener('beforeunload', ask);
  };
}

export const browser: Platform = {
  lasting,
  lengthOf,
  holdPage,
  copy,
  cardForm,
  passkeys: {
    works: 'PublicKeyCredential' in window,
    use,
    make,
    canOffer,
    offer,
    tellKept,
  },
  kept,
  origin: window.location.origin,
  leave: (address) => {
    window.location.assign(address);
  },
  listen: (onChange) => listen(onChange, chance),
  chance,
  shrink,
  // Few pages take a photo, so the first load goes without this. Where it can't be had, there is none.
  portrait: (from) =>
    import('./portrait.ts').then(({ portrait }) => portrait(from)).catch(() => null),
  page: (from) => import('./portrait.ts').then(({ page }) => page(from)).catch(() => null),
  sketch: (place, picture) =>
    import('./portrait.ts').then(({ sketch }) => sketch(place, picture)).catch(() => undefined),
  camera: (place, facing, size) =>
    import('./portrait.ts').then(({ camera }) => camera(place, facing, size)).catch(() => null),
  saveCode,
  print: () => {
    window.print();
  },
  saveFile,
  saveText,
  // eslint-disable-next-line no-restricted-syntax -- the one place where the time comes in
  now: () => new Date(),
  timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
};
