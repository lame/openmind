import type { Schemas } from '../api/client.ts';
import { inLanguage } from '../domain/copy.ts';
import { dateText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { useOwnLanguage } from './company.ts';

/** Why a pass can't be used now, such as "On hold". Nothing for one that can. */
export function useWhyNot(): (pass: Schemas['PassInfo']) => string | undefined {
  const { stopped, passStates } = useMessages().bookingPage;
  return (pass) => {
    const why = pass.stopped ? stopped : passStates[pass.state];
    return pass.state === 'active' ? undefined : why;
  };
}

/** A pass in one line, such as "10 classes · 3 visits left · until June 30, 2027". */
export function usePassText(): (pass: Schemas['PassInfo']) => string {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return ({ name, left, from, until, followed }) =>
    [
      inLanguage(name, language, own),
      left == null ? texts.noLimit : texts.left(left),
      from == null ? undefined : texts.from(dateText(from, language)),
      until == null ? undefined : texts.until(dateText(until, language)),
      followed ? texts.notHereYet : undefined,
    ]
      .filter((fact) => fact !== undefined)
      .join(' · ');
}
