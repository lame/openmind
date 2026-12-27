import { type Command, line } from './command.ts';
import type { Action, Listed } from './instance.ts';
import { flagOf } from './input.ts';
import { type Fields, fieldsOf, isFields, type Json, textOf } from './json.ts';
import { plain } from './output.ts';
import { choicesOf, itemOf, requiredOf, typesOf } from './schema.ts';

const COMMON = `For every command:
  --profile <name>   Acts with another sign-in. See: openmind auth list
  --json             Prints JSON also when a person is watching. A program always gets JSON
  --help             Explains a command or an action`;

const EXITS = `How it ends: 0 done, 1 refused, 2 written in a wrong way, 3 sign in first,
4 a person has to act first, 5 no answer, try again.`;

const rows = (all: readonly (readonly [string, string])[]) => {
  const widest = Math.max(0, ...all.map(([name]) => name.length));
  return all.map(([name, about]) => `  ${name.padEnd(widest)}  ${about}`.trimEnd()).join('\n');
};

export const mainHelp = (commands: readonly Command[]) =>
  [
    'openmind: run a studio from the command line.',
    `Begin with:\n${rows([
      ['openmind auth login <address>', 'Sign in, such as at studio.example'],
      ['openmind guide', 'How an assistant works with this tool'],
    ])}`,
    `Commands:\n${rows(commands.map(({ name, takes, about }) => [`${name} ${takes ?? ''}`.trim(), about]))}`,
    `What Openmind can do is a command too, such as:\n${rows([
      ['openmind search tag', 'Find actions'],
      ['openmind tags', 'All actions about tags'],
      ['openmind create-tag --help', 'What an action takes'],
      ['openmind create-tag --name Regulars --color "#336699" --dry-run', 'Try it first'],
    ])}`,
    COMMON,
    EXITS,
  ].join('\n\n');

export function commandHelp(command: Command): string {
  const options = (command.options ?? []).map(
    ({ name, value, about }) => [`--${name} ${value ?? ''}`.trim(), about] as const,
  );
  const parts = [line(command), command.about, options.length > 0 ? rows(options) : '', COMMON];
  return parts.filter((part) => part !== '').join('\n\n');
}

export const topicHelp = (topic: string, actions: readonly Listed[]) =>
  [
    `Actions about ${topic}:`,
    rows(actions.map(({ name, title }) => [name.replaceAll('_', '-'), plain(title)])),
    '\nopenmind <action> --help says what it takes.',
  ].join('\n');

function takes(schema: Fields): string {
  const types = typesOf(schema);
  const choices = choicesOf(schema);
  if (types.has('array')) {
    return `${takes(itemOf(schema))}, can be given again`;
  }
  if (choices.length > 0 && !types.has('object')) {
    return choices.join('|');
  }
  const words = [...types].filter((type) => type !== 'null');
  return words.map((type) => (type === 'object' ? 'JSON' : type)).join('|') || 'JSON';
}

/** The fields of an object that is always the same are flags of their own. */
function flags(schema: Fields, start: string): readonly (readonly [string, string])[] {
  const required = requiredOf(schema);
  return Object.entries(fieldsOf(schema['properties'])).flatMap(([name, value]) => {
    const field = fieldsOf(value);
    const flag = `${start}${name}`;
    if (typesOf(field).size === 1 && isFields(field['properties'])) {
      return flags(field, `${flag}.`);
    }
    const must = required.includes(name) ? 'Required. ' : '';
    const about = plain(textOf(field['description'])).replaceAll('\n', ' ');
    return [[flagOf(flag), `<${takes(field)}> ${must}${about}`.trim()] as const];
  });
}

/** In quotes that the shells of Linux and macOS take. For Windows there is `--input @file`. */
const quoted = (text: string) =>
  /^[\w./:@-]+$/.test(text) ? text : `'${text.replaceAll("'", "'\\''")}'`;

function example(name: string, input: Json | undefined): string {
  const words = Object.entries(fieldsOf(input)).map(([field, value]) =>
    value === null || typeof value === 'object'
      ? `${flagOf(field)} ${quoted(JSON.stringify(value))}`
      : `${flagOf(field)} ${quoted(String(value))}`,
  );
  return ['openmind', name.replaceAll('_', '-'), ...words].join(' ');
}

const OWN: readonly (readonly [string, string])[] = [
  ['--input <JSON|@file|->', 'All fields at once. Flags count on top of it'],
];
const FOR_CHANGES: readonly (readonly [string, string])[] = [
  ['--dry-run', 'Says what it would do, and changes nothing'],
  ['--wait-for-yes', 'If a person has to agree, waits up to 10 minutes for them'],
  ['--idempotency-key <text>', 'The same key makes a change once, however often it is sent'],
];

export function actionHelp({ name, changes, scope, schema, all }: Action): string {
  const own = flags(schema, '');
  return [
    `openmind ${name.replaceAll('_', '-')}`,
    plain(textOf(all['description'])),
    own.length > 0 ? rows(own) : 'It takes nothing.',
    rows(changes ? [...OWN, ...FOR_CHANGES] : OWN),
    `Example:\n  ${plain(example(name, all['example']))}`,
    scope === '' ? '' : `The sign-in needs: ${scope}`,
  ]
    .filter((part) => part !== '')
    .join('\n\n');
}
