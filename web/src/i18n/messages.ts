import type { client } from './client.ts';
import type { AppLanguage } from './language.ts';
import type { staff } from './staff.ts';

export type { AppLanguage } from './language.ts';
export { pickLanguage } from './language.ts';

type Client = ReturnType<typeof client>;
type Staff = ReturnType<typeof staff>;
export type Messages = Client & Staff;

/** A part of the texts, loaded once and only when someone asks for it. */
interface Part<Texts> {
  /** Its texts, or undefined until they are there. */
  now: Texts | undefined;
  /** Why they did not come, until someone asks for them again. */
  fault: Error | undefined;
  readonly load: () => Promise<Texts>;
}

function part<Texts>(from: () => Promise<Texts>): Part<Texts> {
  let coming: Promise<Texts> | undefined;
  const own: Part<Texts> = {
    now: undefined,
    fault: undefined,
    load: () => {
      own.fault = undefined;
      coming ??= from().then(
        (texts) => {
          own.now = texts;
          return texts;
        },
        (fault: unknown) => {
          coming = undefined;
          own.fault = new Error('The texts did not load', { cause: fault });
          throw own.fault;
        },
      );
      return coming;
    },
  };
  return own;
}

const PARTS = {
  en: {
    client: part(async () => (await import('./client.ts?only=en')).client('en')),
    staff: part(async () => (await import('./staff.ts?only=en')).staff('en')),
  },
  es: {
    client: part(async () => (await import('./client.ts?only=es')).client('es')),
    staff: part(async () => (await import('./staff.ts?only=es')).staff('es')),
  },
};

/** Asks for texts before a screen does, or once more after they did not come. */
export const loadTexts = async (
  language: AppLanguage,
  name: 'client' | 'staff' = 'client',
): Promise<void> => {
  await PARTS[language][name].load();
};

/**
 * Waits on the screen, inside the nearest `Suspense`, for texts that are not there yet. Not with
 * `use`: once they are there it would not be called again, and React then loses count of the hooks
 * that come after it.
 */
function wait<Texts>(own: Part<Texts>): Texts {
  // Asked for again here, a file that is gone would be asked for without end.
  if (own.fault !== undefined) {
    throw own.fault;
  }
  if (own.now === undefined) {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- this is how React is told to wait
    throw own.load();
  }
  return own.now;
}

function lateTexts(language: AppLanguage): Messages {
  const { client, staff } = PARTS[language];
  const find = (name: string | symbol): unknown => {
    const texts = wait(client);
    return name in texts ? Reflect.get(texts, name) : Reflect.get(wait(staff), name);
  };
  const texts = {
    get: (_: object, name: string | symbol) => find(name),
    // For who copies all of them, as in `{ ...messages }`.
    ownKeys: () => [...Object.keys(wait(client)), ...Object.keys(wait(staff))],
    getOwnPropertyDescriptor: (_: object, name: string | symbol) => ({
      value: find(name),
      enumerable: true,
      configurable: true,
    }),
  };
  // eslint-disable-next-line @typescript-eslint/consistent-type-assertions -- each text is looked up when it is read, and the parts have all of them
  return new Proxy({}, texts) as Messages;
}

const MESSAGES: Readonly<Record<AppLanguage, Messages>> = {
  en: lateTexts('en'),
  es: lateTexts('es'),
};

/** To be read while something is drawn: what is not loaded yet is waited for there. */
export const messagesIn = (language: AppLanguage): Messages => MESSAGES[language];
