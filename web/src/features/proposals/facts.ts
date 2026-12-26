import type { Schemas } from '../../api/client.ts';
import { dateText, isDay, timeText } from '../../domain/days.ts';
import type { AppLanguage, Messages } from '../../i18n/messages.ts';

type Change = Schemas['ChangePreview'];
type Names = Schemas['ChangeSetInfo']['names'];

export interface Reader {
  readonly messages: Messages;
  readonly language: AppLanguage;
  readonly names: Names;
}

/** One line of what a change says, such as "Room: Blue room". */
export type Fact = readonly [label: string, value: string];

/** Of use to the server, not to a person who decides. */
const LEFT_OUT = new Set(['version', 'position', 'contact_point_id', 'type']);

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const textIn = (texts: Readonly<Record<string, string>>, key: string): string =>
  Object.hasOwn(texts, key) ? (texts[key] ?? key) : key.replaceAll('_', ' ');

export const actionText = (action: string, { messages }: Reader): string =>
  textIn(messages.proposalsPage.actions, action);

/** What a plain value means to a person. An id is shown as the name of its thing. */
function plain(value: unknown, field: string, reader: Reader): string {
  const { messages, language, names } = reader;
  if (typeof value === 'boolean') {
    return value ? messages.proposalsPage.yes : messages.proposalsPage.no;
  }
  if (typeof value !== 'string') {
    return typeof value === 'number' ? String(value) : '';
  }
  if (isDay(value)) {
    return dateText(value, language);
  }
  return field === 'time'
    ? timeText(value, language)
    : (names[value] ?? word(value, field, messages));
}

/** A word from one of our own lists, in the reader's language. */
function word(value: string, field: string, { schedulePage, settingsPage }: Messages): string {
  const lists: Readonly<Record<string, Readonly<Record<string, string>>>> = {
    days: schedulePage.weekdays,
    kind: settingsPage.kinds,
    delivery: settingsPage.deliveries,
  };
  const list = lists[field];
  return list === undefined ? value : textIn(list, value);
}

/** What an earlier change makes, instead of an id. */
function madeText(value: Record<string, unknown>, { messages, names }: Reader): string | undefined {
  const { made_by: number, field } = value;
  return typeof number === 'number' && typeof field === 'string'
    ? (names[`${String(number)}.${field}`] ?? messages.proposalsPage.madeBy(number))
    : undefined;
}

function read(field: string, value: unknown, reader: Reader, more = ''): Fact[] {
  if (LEFT_OUT.has(field)) {
    return [];
  }
  const label = `${textIn(reader.messages.proposalsPage.fields, field)}${more}`;
  if (isObject(value)) {
    const made = madeText(value, reader);
    return made === undefined ? inside(field, value, reader) : [[label, made]];
  }
  const text = Array.isArray(value)
    ? value.map((one) => plain(one, field, reader)).join(', ')
    : plain(value, field, reader);
  return text === '' ? [] : [[label, text]];
}

/** The fields of a part. Texts in several languages say which one they are in. */
function inside(field: string, part: Record<string, unknown>, reader: Reader): Fact[] {
  return Object.entries(part).flatMap(([name, value]) => {
    if (field === 'copy' && isObject(value)) {
      return Object.entries(value).flatMap(([key, text]) => read(key, text, reader, ` (${name})`));
    }
    return read(name, value, reader);
  });
}

export const factsOf = (change: Change, reader: Reader): Fact[] => inside('', change.input, reader);
