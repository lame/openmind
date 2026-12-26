import type { Failure } from '../api/client.ts';
import { dayText } from '../domain/days.ts';
import { fill } from './fill.ts';
import type { AppLanguage } from './messages.ts';
import { messagesIn } from './messages.ts';

/** A failure as a sentence for the person. */
export function explain(failure: Failure, language: AppLanguage): string {
  const messages = messagesIn(language);
  if (failure.type === 'offline') {
    return messages.offline;
  }
  const { code, params = {}, reference } = failure.problem;
  // A server that is newer than this app may know more codes.
  const known: Readonly<Record<string, string | undefined>> = messages.problems;
  const sentence = known[code] ?? messages.problems.unavailable;
  const { day } = params;
  const said = day === undefined ? {} : { day: dayText(String(day), language) };
  return fill(sentence, { ...params, ...said, reference });
}
