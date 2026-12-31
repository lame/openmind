import { pickLanguage } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { CardForm, CardFormAsk } from '../platform/platform.ts';
import { askPerson, putCardNumber, type MadeUpKind } from './made-up-cards.tsx';

type Fields = Readonly<Record<string, unknown>>;
const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null;

type Now = 'taken' | 'declined' | 'bank_asks';

interface Texts {
  readonly unknown: string;
  readonly declined: string;
  readonly refused: string;
}

interface Attempt {
  readonly send: typeof fetch;
  readonly document: Document;
  readonly secret: string;
  readonly going: AbortSignal;
  readonly isGone: () => boolean;
  readonly texts: Texts;
}

/** What the server said of the card, if it said something we know. */
function readNow(answer: unknown): Now | null {
  if (!isFields(answer)) {
    return null;
  }
  const now = answer['now'];
  return now === 'taken' || now === 'declined' || now === 'bank_asks' ? now : null;
}

async function post(
  send: typeof fetch,
  path: string,
  input: Readonly<Record<string, string | boolean>>,
): Promise<Response | null> {
  try {
    return await send(path, { method: 'POST', body: JSON.stringify(input) });
  } catch {
    return null;
  }
}

/** What the server said of the card that was typed. */
async function answerCard(attempt: Attempt, card: MadeUpKind): Promise<Now | null> {
  const response = await post(attempt.send, '/api/try-out/card', {
    secret: attempt.secret,
    card,
  });
  if (!response?.ok) {
    return null;
  }
  return readNow(await response.json().catch(() => null));
}

async function askBank(attempt: Attempt): Promise<string | null> {
  const good = await askPerson(attempt.document, attempt.going);
  if (good === null || attempt.isGone()) {
    return '';
  }
  const bank = await post(attempt.send, '/api/try-out/bank', {
    secret: attempt.secret,
    good,
  });
  if (attempt.isGone() || !bank?.ok) {
    return '';
  }
  return good ? null : attempt.texts.refused;
}

async function payWith(attempt: Attempt, card: MadeUpKind): Promise<string | null> {
  const now = await answerCard(attempt, card);
  if (attempt.isGone()) {
    return '';
  }
  if (now === 'taken') {
    return null;
  }
  if (now === 'declined') {
    return attempt.texts.declined;
  }
  return now === 'bank_asks' ? askBank(attempt) : '';
}

/** What stands in the place of Stripe in a try-out studio on our own pages: four cards, and a bank that asks. */
export function madeUpForm(
  send: typeof fetch,
  document: Document,
): (asked: CardFormAsk) => Promise<CardForm | null> {
  return (asked) => {
    const field = putCardNumber(asked.place, asked.language);
    const going = new AbortController();
    const isGone = (): boolean => going.signal.aborted;
    const texts = tryOut[pickLanguage([asked.language])];
    const attempt: Attempt = {
      send,
      document,
      secret: asked.clientSecret,
      going: going.signal,
      isGone,
      texts,
    };
    const close = () => {
      if (isGone()) {
        return;
      }
      going.abort();
      field.close();
    };
    const pay = async (): Promise<string | null> => {
      if (isGone()) {
        return '';
      }
      const card = field.kind();
      if (card === null) {
        return texts.unknown;
      }
      return payWith(attempt, card);
    };
    return Promise.resolve({ send: pay, close });
  };
}
