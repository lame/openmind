import { type ReactNode, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { LanguageProvider, useLanguage } from '../i18n/context.ts';
import { pickLanguage } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { BoxFormAsk, BoxStripe, Typed } from '../platform/box-form.ts';
import { Input } from '../ui/field.tsx';
import { Button, Dialog, Row } from '../ui/page.tsx';

const CARDS = [
  { kind: 'good', number: '4242 4242 4242 4242' },
  { kind: 'empty', number: '4000 0000 0000 0002' },
  { kind: 'careful', number: '4000 0025 0000 3155' },
  { kind: 'late', number: '4111 1111 1111 1111' },
] as const;

const digits = (text: string): string => text.replaceAll(/[\s-]/g, '');

const useTexts = () => tryOut[useLanguage()];

function CardNumber({ onType }: { onType: (text: string) => void }) {
  const texts = useTexts();
  return (
    <>
      <Input
        name="try_out_card"
        label={texts.number}
        inputMode="numeric"
        autoComplete="off"
        onType={onType}
      />
      <p>{texts.hint}</p>
      <ul>
        {CARDS.map(({ kind, number }) => (
          <li key={kind}>
            {number}: {texts.cards[kind]}
          </li>
        ))}
      </ul>
    </>
  );
}

function Bank({ onAnswer }: { onAnswer: (isGood: boolean) => void }) {
  const texts = useTexts();
  const no = () => {
    onAnswer(false);
  };
  return (
    <Dialog title={texts.bank} onClose={no}>
      <p>{texts.asks}</p>
      <Row>
        <Button
          onPress={() => {
            onAnswer(true);
          }}
        >
          {texts.yes}
        </Button>
        <Button quiet onPress={no}>
          {texts.no}
        </Button>
      </Row>
    </Dialog>
  );
}

/** Shows something in a place, and answers what takes both away. */
function show(place: HTMLElement, language: string, children: ReactNode): () => void {
  const root = createRoot(place);
  root.render(
    <StrictMode>
      <LanguageProvider value={pickLanguage([language])}>{children}</LanguageProvider>
    </StrictMode>,
  );
  return () => {
    // React takes nothing away while it is drawing.
    queueMicrotask(() => {
      root.unmount();
      place.remove();
    });
  };
}

function form({ place, language }: BoxFormAsk) {
  let typed = '';
  const close = show(
    place,
    language,
    <CardNumber
      onType={(text) => {
        typed = digits(text);
      }}
    />,
  );
  const read = (): Typed => {
    const card = CARDS.find(({ number }) => digits(number) === typed);
    return card === undefined
      ? { wrong: tryOut[pickLanguage([language])].unknown }
      : { token: `ctoken_${card.kind}` };
  };
  return { read: () => Promise.resolve(read()), draw: () => undefined, close };
}

/** `null` if nobody waits for the answer any more. */
const askPerson = (document: Document, gone: AbortSignal): Promise<boolean | null> =>
  new Promise((resolve) => {
    const place = document.createElement('div');
    document.body.append(place);
    const answer = (isGood: boolean | null) => {
      close();
      resolve(isGood);
    };
    const close = show(place, document.documentElement.lang, <Bank onAnswer={answer} />);
    gone.addEventListener('abort', () => {
      answer(null);
    });
  });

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
