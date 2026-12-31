import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { dateText, instantText, isDay, isInstant, timeText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import type { AppLanguage, Messages } from '../../i18n/messages.ts';
import { AMOUNTS } from './generated.ts';

type Change = Schemas['ChangePreview'];
type Names = Schemas['ChangeSetInfo']['names'];

export interface Reader {
  readonly messages: Messages;
  readonly language: AppLanguage;
  readonly names: Names;
  /** Of every amount. Missing when the company uses several. */
  readonly currency: string | null;
}

/** With the fields of this action that hold an amount. */
interface OfAction extends Reader {
  readonly amounts: readonly string[];
}

/** One line of what a change says, such as "Room: Blue room". */
export type Fact = readonly [label: string, value: string];

/** In hundredths of a percent. */
const PARTS = new Set(['bps', 'share_bps', 'sure_at_bps']);

/** Of use to the server, not to a person who decides. */
const LEFT_OUT = new Set(['version', 'flag_version', 'position', 'type']);

/** As every id of ours. */
const ID = /^[a-z]{3}_[0-9a-z]{26}$/;

/** Said in several languages, with nothing but the text in each. */
const BY_LANGUAGE = new Set(['ask', 'options']);

/** A time of the day, such as 09:30. */
const CLOCK = /^([01]\d|2[0-3]):[0-5]\d$/;

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const textIn = (texts: Readonly<Record<string, string>>, key: string): string =>
  Object.hasOwn(texts, key) ? (texts[key] ?? key) : key.replaceAll('_', ' ');

const nameIn = (names: Names, key: string): string | undefined =>
  Object.hasOwn(names, key) ? names[key] : undefined;

export const actionText = (action: string, { messages }: Reader): string =>
  textIn(messages.proposalsPage.actions, action);

/** What a plain value means to a person. An id is shown as the name of its thing. */
function plain(value: unknown, field: string, reader: OfAction): string {
  const { messages, language, currency, amounts } = reader;
  const texts = messages.proposalsPage;
  if (typeof value === 'boolean') {
    return value ? texts.yes : texts.no;
  }
  if (typeof value === 'number') {
    // Hundredths of a percent are nothing that anyone reads.
    const plainly = PARTS.has(field) ? `${value / 100}%` : String(value);
    return amounts.includes(field) ? moneyText(cents(value), currency, language) : plainly;
  }
  if (typeof value === 'string') {
    return written(value, field, reader);
  }
  return Object.hasOwn(texts.whenNothing, field) ? textIn(texts.whenNothing, field) : '';
}

/** A day, a time, the name of a thing, or a word. */
function written(value: string, field: string, { messages, language, names }: Reader): string {
  if (isDay(value)) {
    return dateText(value, language);
  }
  if (isInstant(value)) {
    return instantText(value, language);
  }
  return CLOCK.test(value)
    ? timeText(value, language)
    : (nameIn(names, value) ??
        (ID.test(value) ? messages.proposalsPage.nameless : word(value, field, messages)));
}

/** A word from one of our own lists, in the reader's language. */
function word(
  value: string,
  field: string,
  {
    boardPage,
    flagsPage,
    groupsPage,
    notesPage,
    proposalsPage,
    schedulePage,
    settingsPage,
    onlinePage,
    videosOfficePage,
  }: Messages,
): string {
  const lists: Readonly<Record<string, Readonly<Record<string, string>>>> = {
    ...flagsPage.proposed.words,
    of: { ...groupsPage.ofs, ...flagsPage.proposed.words.of },
    holds: groupsPage.holding,
    audience: notesPage.audiences,
    state: {
      ...flagsPage.proposed.words.state,
      ...boardPage.projectStates,
      ...boardPage.states,
    },
    to: boardPage.ways,
    priority: boardPage.priorities,
    review: { needed: boardPage.needed, not_needed: boardPage.not_needed },
    days: schedulePage.weekdays,
    kind: {
      ...settingsPage.kinds,
      ...onlinePage.kinds,
      ...proposalsPage.formKinds,
      ...flagsPage.proposed.words.kind,
    },
    sign_again: proposalsPage.signAgain,
    access: videosOfficePage.access,
    delivery: settingsPage.deliveries,
    starts: proposalsPage.starts,
    digital: proposalsPage.digital,
    weekday: schedulePage.weekdays,
    way: proposalsPage.ways,
    paid: proposalsPage.paid,
    kept: proposalsPage.kept,
    held_at: proposalsPage.heldAt,
    new_clients: proposalsPage.newClients,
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
const said = (value: unknown, field: string, reader: OfAction): string =>
  (isObject(value) ? madeText(value, reader) : undefined) ?? plain(value, field, reader);

function read(field: string, value: unknown, reader: OfAction, more = ''): Fact[] {
  if (LEFT_OUT.has(field)) {
    return [];
  }
  const texts = reader.messages.proposalsPage;
  const label = `${textIn(texts.fields, field)}${more}`;
  if (isObject(value)) {
    // What a flag gives is for a page to read, so nothing of it is ours to put in words.
    const made = field === 'value' ? JSON.stringify(value) : madeText(value, reader);
    return made === undefined ? inside(field, value, reader, more) : [[label, made]];
  }
  if (Array.isArray(value) && value.some((one) => isPart(one, reader))) {
    return value.flatMap((one, at) => read(field, one, reader, `${more} (${String(at + 1)})`));
  }
  const text = Array.isArray(value)
    ? value.map((one) => said(one, field, reader)).join(', ')
    : plain(value, field, reader);
  // Said too, because a change may take something away.
  return [[label, text === '' ? texts.nothing : text]];
}

const isPart = (value: unknown, reader: OfAction): boolean =>
  isObject(value) && madeText(value, reader) === undefined;

/** A group of clients is all that is asked of them, so what is not asked is no fact. */
const isAsked = ([, value]: [string, unknown]): boolean =>
  value !== null && !(Array.isArray(value) && value.length === 0);

/** The fields of a part. Texts in several languages say which one they are in. */
function inside(field: string, part: Record<string, unknown>, reader: OfAction, more = ''): Fact[] {
  const texts = reader.messages.proposalsPage;
  if (part['type'] === 'next_free_time') {
    return [[textIn(texts.fields, field), texts.nextFreeTime]];
  }
  if (BY_LANGUAGE.has(field)) {
    return Object.entries(part).flatMap(([language, text]) =>
      read(field, text, reader, `${more} (${language})`),
    );
  }
  const kind = kindText(part, reader);
  const first: Fact[] = kind === undefined ? [] : [[`${textIn(texts.fields, field)}${more}`, kind]];
  const asked = field === 'audience' ? Object.entries(part).filter(isAsked) : Object.entries(part);
  const others = asked.flatMap(([name, value]): Fact[] => {
    if (kind !== undefined && name === 'count') {
      return [];
    }
    if (field === 'coverage' && value === null) {
      return [[`${textIn(texts.fields, name)}${more}`, texts.any]];
    }
    if (field === 'copy' && isObject(value)) {
      return Object.entries(value).flatMap(([key, text]) => read(key, text, reader, ` (${name})`));
    }
    return read(name, value, reader, more);
  });
  return [...first, ...others];
}

/** Which one it is of a few kinds, such as "6 months" or "New clients". */
function kindText(
  { type, count }: Record<string, unknown>,
  { messages }: Reader,
): string | undefined {
  const { kinds, counted } = messages.proposalsPage;
  if (typeof type !== 'string') {
    return undefined;
  }
  const say = Object.entries(counted).find(([name]) => name === type)?.[1];
  return typeof count === 'number' && say !== undefined ? say(count) : textIn(kinds, type);
}

/** The dates of a price are moments, and its end is the first one without it. */
function forPrices(reader: Reader): Reader {
  const { messages } = reader;
  const { proposalsPage: page } = messages;
  const fields = { ...page.fields, ...page.priceFields };
  const whenNothing = { ...page.whenNothing, from: page.now };
  return { ...reader, messages: { ...messages, proposalsPage: { ...page, fields, whenNothing } } };
}

/** A code holds from a moment on, as a price does, and may have no limit. */
function forDiscounts(asked: Reader): Reader {
  const reader = forPrices(asked);
  const { proposalsPage: page } = reader.messages;
  const fields = { ...page.fields, ...page.discountFields };
  const [most_uses, most_each] = [page.noLimit, page.noLimit];
  const whenNothing = { ...page.whenNothing, most_uses, most_each };
  return {
    ...reader,
    messages: { ...reader.messages, proposalsPage: { ...page, fields, whenNothing } },
  };
}

/** What an email asks of a class is who came to it. */
function forCampaigns(reader: Reader): Reader {
  const { messages } = reader;
  const { groupsPage, proposalsPage: page } = messages;
  const fields = { ...page.fields, service_ids: groupsPage.services };
  return { ...reader, messages: { ...messages, proposalsPage: { ...page, fields } } };
}

/** Hours of a day, where other actions have days. */
function forHours(reader: Reader): Reader {
  const { messages } = reader;
  const { proposalsPage: page } = messages;
  const fields = { ...page.fields, ...page.hourFields };
  return { ...reader, messages: { ...messages, proposalsPage: { ...page, fields } } };
}

/** Flags and segments have words of their own. */
function forFlags(reader: Reader): Reader {
  const { messages } = reader;
  const { proposalsPage: page, flagsPage } = messages;
  const fields = { ...page.fields, ...flagsPage.proposed.fields };
  const kinds = { ...page.kinds, ...flagsPage.proposed.kinds };
  const whenNothing = { ...page.whenNothing, ...flagsPage.proposed.whenNothing };
  const proposalsPage = { ...page, fields, kinds, whenNothing };
  return { ...reader, messages: { ...messages, proposalsPage } };
}

/** Tasks and projects, with the words of the board. */
function forTasks(reader: Reader): Reader {
  const { messages } = reader;
  const { boardPage: board, proposalsPage: page } = messages;
  const { parts } = board;
  const fields = {
    ...page.fields,
    ...parts,
    notes: board.notes,
    minutes: page.fields.minutes,
    task_id: board.title,
    text: parts.comment,
    comment: parts.comment,
    to: board.whereTo,
    reason: board.whyLater,
    before: board.place,
    task_lane_id: parts.lane,
    task_kind_id: parts.kind,
    project_id: parts.project,
    person_id: parts.person,
    led_by: board.ledBy,
    lanes: board.rows,
    kinds: board.kinds,
  };
  return { ...reader, messages: { ...messages, proposalsPage: { ...page, fields } } };
}

/** Hours, with the words of the time cards. */
function forHoursWorked(reader: Reader): Reader {
  const { messages } = reader;
  const { boardPage: board, timePage: time, proposalsPage: page } = messages;
  const fields = {
    ...page.fields,
    day: time.day,
    monday: time.monday,
    task_id: board.title,
    time_line_id: time.line,
    note: time.note,
    reason: time.reason,
  };
  const whenNothing = { ...page.whenNothing, task_id: time.other };
  return {
    ...reader,
    messages: { ...messages, proposalsPage: { ...page, fields, whenNothing } },
  };
}

const READERS: Readonly<Record<string, (reader: Reader) => Reader>> = {
  set_price: forPrices,
  create_campaign: forCampaigns,
  change_campaign: forCampaigns,
  create_discount: forDiscounts,
  change_discount: forDiscounts,
  set_bookable_hours: forHours,
  create_flag: forFlags,
  change_flag: forFlags,
  set_flag_state: forFlags,
  set_flag: forFlags,
  plan_flag_change: forFlags,
  cancel_flag_plan: forFlags,
  save_flag_segment: forFlags,
  remove_flag_segment: forFlags,
  list_in_segment: forFlags,
  create_metric: forFlags,
  change_metric: forFlags,
  create_flag_test: forFlags,
  change_flag_test: forFlags,
  start_flag_test: forFlags,
  stop_flag_test: forFlags,
  create_task: forTasks,
  change_task: forTasks,
  move_task: forTasks,
  postpone_task: forTasks,
  comment_on_task: forTasks,
  create_project: forTasks,
  change_project: forTasks,
  set_up_board: forTasks,
  save_time_line: forHoursWorked,
  remove_time_line: forHoursWorked,
  send_week: forHoursWorked,
};

export function factsOf({ action, input }: Change, asked: Reader): Fact[] {
  const reader = { ...(READERS[action]?.(asked) ?? asked), amounts: AMOUNTS[action] ?? [] };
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
