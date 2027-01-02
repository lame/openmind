import { createContext, type ReactNode, useContext } from 'react';
import type { Answers } from '../api/started.ts';

const Kept = createContext<Answers>({});

/** What was typed on another day, for the fields inside. */
export const KeptProvider = Kept.Provider;

/** What was kept of a field, or nothing if it was not on the screen then. */
export const useKept = (name: string): readonly string[] | undefined => useContext(Kept)[name];

/** The languages that something was typed in, such as in `copy.es.name`. Somebody who reads another one
 * would not see those fields, and lose what they say. */
export function useKeptLanguages(): readonly string[] {
  return Object.entries(useContext(Kept)).flatMap(([name, values]) => {
    const tag = /(?:^|\.)copy\.([^.]+)\.[^.]+$/u.exec(name)?.[1];
    return tag === undefined || values.every((value) => value === '') ? [] : [tag];
  });
}

/** For a choice that decides what else is asked: what was kept, as long as it can still be chosen. */
export function useKeptChoice<One extends string>(
  name: string,
  choices: readonly One[],
  otherwise: One,
): One {
  const kept = useKept(name)?.[0];
  return choices.find((one) => one === kept) ?? otherwise;
}

/** What was kept belongs to an answer that is another one now, so the fields begin anew. */
export function KeptOnlyIf({ is, children }: { is: boolean; children: ReactNode }) {
  const kept = useContext(Kept);
  return <Kept value={is ? kept : {}}>{children}</Kept>;
}

const NEVER_KEPT = ['password', 'file', 'search', 'hidden'];

const isOff = (field: HTMLInputElement): boolean =>
  (field.type === 'checkbox' || field.type === 'radio') && !field.checked;

/** What stands in one thing of a form, or null for what is never kept, such as a button. */
function standingIn(one: Element): readonly string[] | null {
  if (one instanceof HTMLSelectElement || one instanceof HTMLTextAreaElement) {
    return [one.value];
  }
  if (!(one instanceof HTMLInputElement) || NEVER_KEPT.includes(one.type)) {
    return null;
  }
  return isOff(one) ? [] : [one.value];
}

/**
 * What stands in the fields of a form, by their names. A box without a tick is there with nothing,
 * so that it is not taken for one that was never shown. Never a password.
 */
export function answersIn(form: HTMLFormElement): Answers {
  const answers = new Map<string, readonly string[]>();
  for (const one of form.elements) {
    const name = one.getAttribute('name') ?? '';
    const values = standingIn(one);
    if (values !== null && name !== '') {
      answers.set(name, [...(answers.get(name) ?? []), ...values]);
    }
  }
  return Object.fromEntries(answers);
}
