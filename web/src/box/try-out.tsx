import { useEffect, useState } from 'react';
import { useLanguage } from '../i18n/context.ts';
import { pickLanguage } from '../i18n/messages.ts';
import { tryOut } from '../i18n/texts/try-out.ts';
import type { BoxFormAsk, BoxStripe, Typed } from '../platform/box-form.ts';
import type { RobotAsk, RobotWidget } from '../platform/robot-check.ts';
import { askPerson, putCardNumber, showIn } from '../parts/made-up-cards.tsx';
import { Tick } from '../ui/field.tsx';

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

function Robot({
  asked,
  resetRef,
}: {
  asked: RobotAsk;
  resetRef: { current: (() => void) | null };
}) {
  const texts = tryOut[useLanguage()];
  const [round, setRound] = useState(0);
  useEffect(() => {
    resetRef.current = () => {
      setRound((before) => before + 1);
    };
    return () => {
      resetRef.current = null;
    };
  }, [resetRef]);
  return (
    <Tick
      key={round}
      name="try_out_person"
      label={texts.person}
      on={false}
      onTick={(isOn) => {
        asked.onAnswer(isOn ? 'made-up-person' : null);
      }}
    />
  );
}

/** What stands in the place of Turnstile in a try-out studio: one box to tick. */
export function madeUpRobots(asked: RobotAsk): Promise<RobotWidget | null> {
  const resetRef: { current: (() => void) | null } = { current: null };
  const close = showIn(asked.place, asked.language, <Robot asked={asked} resetRef={resetRef} />);
  return Promise.resolve({
    again: () => {
      asked.onAnswer(null);
      resetRef.current?.();
    },
    close,
  });
}
