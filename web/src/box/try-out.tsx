import { pickLanguage } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { BoxFormAsk, BoxStripe, Typed } from '../platform/box-form.ts';
import { askPerson, putCardNumber } from '../parts/made-up-cards.tsx';

function form({ place, language }: BoxFormAsk) {
  const field = putCardNumber(place, language);
  const read = (): Typed => {
    const kind = field.kind();
    return kind === null
      ? { wrong: tryOut[pickLanguage([language])].unknown }
      : { token: `ctoken_${kind}` };
  };
  return { read: () => Promise.resolve(read()), draw: () => undefined, close: field.close };
}

/** What stands in the place of Stripe in a try-out studio: four cards, and a bank that asks. */
export const madeUpStripe = (send: typeof fetch, document: Document): BoxStripe => ({
  form: (asked) => Promise.resolve(form(asked)),
  bankCheck: async (secret, gone) => {
    const good = await askPerson(document, gone);
    if (good === null) {
      return false;
    }
    const body = JSON.stringify({ secret, good });
    const { ok } = await send('/api/try-out/bank', { method: 'POST', body });
    return ok;
  },
});
