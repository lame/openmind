import { expect, it } from 'vitest';
import { made } from './generated.ts';
import { rules as ours } from '../../domain/rules/generated.ts';
import { hold, type Rule, type Rules } from '../../domain/rules/rules.ts';

const NONE: Rules = { kinds: {}, shared: {}, paths: {} };
/** What is said about one field. A 0 stands for what is no number, and is no mistake by itself. */
const says = (rules: Rules, rule: Rule, value: unknown) =>
  hold(rules, rule, value).find((one) => one.isZero !== true)?.code ?? null;

const names = made.kinds.map(({ kind, pattern }) => [kind, pattern] as const);

it.each(names)('takes and refuses a text as the server does: %s %s', (kind, pattern) => {
  const one = made.kinds.find((form) => form.kind === kind && form.pattern === pattern);
  const rules = { ...NONE, kinds: { [kind]: { pattern, most: one?.most ?? 0 } } };
  const takes = made.texts.map((text) => says(rules, { is: 'kind', kind }, text) === null);
  const reads = made.texts.map((_, at) => one?.reads[at] === 1);
  const differ = made.texts.filter((_, at) =>
    // Where the server knows more, such as which time zones there are, it may refuse more.
    one?.is_whole === true ? takes[at] !== reads[at] : reads[at] === true && takes[at] !== true,
  );
  expect(differ).toEqual([]);
  expect(takes).toContain(true);
  expect(takes).toContain(false);
});

it.each(made.words)('says what the server says about $is of $least to $most', (words) => {
  const { is, least, most } = words;
  const said = made.texts.map((text) => says(NONE, { is, least, most }, text));
  expect(said).toEqual(words.says);
});

it('says what the server says about a new password', () => {
  const rule = { is: 'password', least: 10, most: 128 } as const;
  // Of nothing at all the server says that it is too short, and the form that it is missing.
  const all = made.passwords.map((one, at) => (made.texts[at] === '' ? 'missing' : one));
  expect(made.texts.map((text) => says(NONE, rule, text))).toEqual(all);
  expect(ours.shared['SetPassword']).toEqual({ is: 'fields', of: { password: rule } });
});

it.each(made.wholes)(
  'says what the server says about $least to $most',
  ({ least, most, says: all }) => {
    const said = made.numbers.map((number) => says(NONE, { is: 'whole', least, most }, number));
    expect(said).toEqual(all);
  },
);

it('has tried every kind that a request has', () => {
  const tried = made.kinds.map(({ pattern }) => pattern);
  const untried = Object.entries(ours.kinds).filter(([, { pattern }]) => !tried.includes(pattern));
  expect(untried).toEqual([]);
});

it('names a field as the server does', () => {
  const line: Rule = { is: 'line', least: 1, most: 3 };
  const rule: Rule = {
    is: 'fields',
    of: {
      copy: { is: 'map', of: { is: 'fields', of: { name: line } } },
      steps: { is: 'list', of: { is: 'fields', of: { key: line } } },
      when: {
        is: 'either',
        of: [
          { is: 'fields', of: { type: { is: 'word', word: 'at' }, day: line } },
          { is: 'fields', of: { type: { is: 'word', word: 'none' } } },
        ],
      },
    },
  };
  const value = {
    copy: { en: { name: 'Bay' }, es: { name: '' } },
    steps: [{ key: 'a' }, { key: 'long' }],
    when: { type: 'at', day: '' },
  };
  expect(hold(NONE, rule, value)).toMatchObject([
    { field: 'copy.name', exact: 'copy.es.name', code: 'missing' },
    { field: 'steps.key', exact: 'steps.1.key', code: 'too_long' },
    { field: 'when.day', exact: 'when.day', code: 'missing' },
  ]);
  expect(hold(NONE, rule, { ...value, when: { type: 'none', day: '' } })).toHaveLength(2);
});
