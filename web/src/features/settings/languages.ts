import type { Choice } from '../../ui/field.tsx';

const SPOKEN: readonly Choice[] = [
  ['en', 'English'],
  ['es', 'Español'],
];

/** What can be chosen, with the one that is set now, such as `es-US`. */
export const LANGUAGES = (now: string): readonly Choice[] =>
  SPOKEN.some(([tag]) => tag === now) ? SPOKEN : [...SPOKEN, [now, now]];
