import type { Schemas } from '../../api/client.ts';
import { dateText, instantText, isDay, isInstant, timeText } from '../../domain/days.ts';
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
const LEFT_OUT = new Set(['version', 'position', 'type']);

/** As every id of ours. */
const ID = /^[a-z]{3}_[0-9a-z]{26}$/;

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const textIn = (texts: Readonly<Record<string, string>>, key: string): string =>
  Object.hasOwn(texts, key) ? (texts[key] ?? key) : key.replaceAll('_', ' ');

const nameIn = (names: Names, key: string): string | undefined =>
  Object.hasOwn(names, key) ? names[key] : undefined;

export const actionText = (action: string, { messages }: Reader): string =>
  textIn(messages.proposalsPage.actions, action);

/** What a plain value means to a person. An id is shown as the name of its thing. */
function plain(value: unknown, field: string, reader: Reader): string {
  const { messages, language, names } = reader;
  const texts = messages.proposalsPage;
  if (typeof value === 'boolean') {
    return value ? texts.yes : texts.no;
  }
  if (typeof value !== 'string') {
    return typeof value === 'number' ? String(value) : '';
  }
  if (isDay(value)) {
    return dateText(value, language);
  }
  if (isInstant(value)) {
    return instantText(value, language);
  }
  return field === 'time'
    ? timeText(value, language)
    : (nameIn(names, value) ?? (ID.test(value) ? texts.nameless : word(value, field, messages)));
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
  // The server sees it so too: with anything more it is something else.
  return Object.keys(value).length === 2 && typeof number === 'number' && typeof field === 'string'
    ? (nameIn(names, `${String(number)}.${field}`) ?? messages.proposalsPage.madeBy(number))
    : undefined;
}

/** One value as text. An object is what an earlier change makes. */
const said = (value: unknown, field: string, reader: Reader): string =>
  (isObject(value) ? madeText(value, reader) : undefined) ?? plain(value, field, reader);

function read(field: string, value: unknown, reader: Reader, more = ''): Fact[] {
  if (LEFT_OUT.has(field)) {
    return [];
  }
  const texts = reader.messages.proposalsPage;
  const label = `${textIn(texts.fields, field)}${more}`;
  if (isObject(value)) {
    const made = madeText(value, reader);
    return made === undefined ? inside(field, value, reader, more) : [[label, made]];
  }
  if (Array.isArray(value) && value.some((one) => isPart(one, reader))) {
    return value.flatMap((one, at) => read(field, one, reader, ` (${String(at + 1)})`));
  }
  const text = Array.isArray(value)
    ? value.map((one) => said(one, field, reader)).join(', ')
    : plain(value, field, reader);
  // Said too, because a change may take something away.
  return [[label, text === '' ? texts.nothing : text]];
}

const isPart = (value: unknown, reader: Reader): boolean =>
  isObject(value) && madeText(value, reader) === undefined;

/** The fields of a part. Texts in several languages say which one they are in. */
function inside(field: string, part: Record<string, unknown>, reader: Reader, more = ''): Fact[] {
  const texts = reader.messages.proposalsPage;
  if (part['type'] === 'next_free_time') {
    return [[textIn(texts.fields, field), texts.nextFreeTime]];
  }
  return Object.entries(part).flatMap(([name, value]) => {
    if (field === 'copy' && isObject(value)) {
      return Object.entries(value).flatMap(([key, text]) => read(key, text, reader, ` (${name})`));
    }
    return read(name, value, reader, more);
  });
}

export function factsOf({ action, input }: Change, reader: Reader): Fact[] {
  const { fields, askedTime } = reader.messages.proposalsPage;
  const facts = inside('', input, reader);
  // Without a time it is the one in the name of the post.
  return action === 'approve_post' && input['when'] == null
    ? [
        ...facts.filter(([label]) => label !== textIn(fields, 'when')),
        [textIn(fields, 'when'), askedTime],
      ]
    : facts;
}
