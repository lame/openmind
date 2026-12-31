import { type ReactNode, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { LanguageProvider, useLanguage } from '../i18n/context.ts';
import { pickLanguage } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import { Input } from '../ui/field.tsx';
import { Button, Dialog, Row } from '../ui/page.tsx';

const CARDS = [
  { kind: 'good', number: '4242 4242 4242 4242' },
  { kind: 'empty', number: '4000 0000 0000 0002' },
  { kind: 'careful', number: '4000 0025 0000 3155' },
  { kind: 'late', number: '4111 1111 1111 1111' },
] as const;

export type MadeUpKind = (typeof CARDS)[number]['kind'];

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
export function showIn(place: HTMLElement, language: string, children: ReactNode): () => void {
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

export interface TypedCard {
  /** Which of the four cards was typed, or `null` if none was. */
  readonly kind: () => MadeUpKind | null;
  readonly close: () => void;
}

/** Puts the number field into a place, and says which of the four cards was typed. */
export function putCardNumber(place: HTMLElement, language: string): TypedCard {
  let typed = '';
  const close = showIn(
    place,
    language,
    <CardNumber
      onType={(text) => {
        typed = digits(text);
      }}
    />,
  );
  const kind = (): MadeUpKind | null =>
    CARDS.find(({ number }) => digits(number) === typed)?.kind ?? null;
  return { kind, close };
}

/** `null` if nobody waits for the answer any more. */
export const askPerson = (document: Document, gone: AbortSignal): Promise<boolean | null> =>
  new Promise((resolve) => {
    const place = document.createElement('div');
    document.body.append(place);
    const answer = (isGood: boolean | null) => {
      close();
      resolve(isGood);
    };
    const close = showIn(place, document.documentElement.lang, <Bank onAnswer={answer} />);
    if (gone.aborted) {
      answer(null);
      return;
    }
    gone.addEventListener('abort', () => {
      answer(null);
    });
  });
