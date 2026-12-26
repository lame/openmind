import type { Failure } from '../api/client.ts';
import { dayText } from '../domain/days.ts';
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
  const facts: Readonly<Record<string, string | number | undefined>> = { ...params, reference };
  return sentence.replaceAll(/\{(\w+)\}/g, (_, name: string) => {
    const fact = facts[name] ?? '';
    return name === 'day' ? dayText(String(fact), language) : String(fact);
  });
}
