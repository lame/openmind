// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

type Import = Schemas['ImportInfo'];

const passes: Schemas['ImportFileInfo'] = {
  file_id: 'fil_1',
  name: 'passes.csv',
  rows_read: 0,
  complete: true,
  read: false,
  headers: ['Client ID', 'Pricing Option', 'Remaining'],
  sample: [['100', 'Ten classes', '7']],
  layout: null,
  likely: {
    part: 'passes',
    columns: { person_id: 0, product: 1 },
    writing: { days: 'day_first', decimals: 'point', country_code: null },
  },
  fits: { passes: { person_id: 0, product: 1 }, people: { person_id: 0 } },
};

const templates: Schemas['ImportTemplate'][] = [
  {
    part: 'people',
    fields: [
      { field: 'person_id', wanted: 'optional' },
      { field: 'email', wanted: 'one_of' },
      { field: 'phone', wanted: 'one_of' },
    ],
  },
  {
    part: 'passes',
    fields: [
      { field: 'person_id', wanted: 'needed' },
      { field: 'product', wanted: 'needed' },
      { field: 'visits_left', wanted: 'needed' },
    ],
  },
];

const fresh: Import = {
  import_id: 'imp_1',
  studio_id: 'stu_1',
  source: 'mindbody',
  state: 'open',
  busy: null,
  fault: null,
  visits_taken_when_booked: true,
  files: [],
  names: [],
  choices: [],
  counts: [],
  compared: [],
  currency: 'USD',
  bills_wait: false,
  cards: { missing: 0, asked_at: null, taken: true },
  direct: 'files_only',
  account: null,
  fetched_at: null,
  asked: null,
  live: false,
  follows: ['workshops', 'private_sessions', 'classes'],
};

const names: Partial<Import> = {
  names: [
    { kind: 'service', plain: 'flow', name: 'Flow', decision: 'open', our_id: 'svc_1' },
    { kind: 'staff', plain: 'bo l', name: 'Bo L.', decision: 'open', our_id: null },
    { kind: 'pass', plain: 'ten', name: 'Ten', decision: 'ours', our_id: 'prd_1' },
  ],
  choices: [
    { kind: 'service', our_id: 'svc_1', name: 'Slow Flow' },
    { kind: 'staff', our_id: 'per_2', name: 'Bo Lee' },
    { kind: 'pass', our_id: 'prd_1', name: 'Ten classes' },
  ],
};

const applied: Partial<Import> = {
  state: 'applied',
  counts: [
    { part: 'people', verdict: 'same', rows: 90, troubled: 0 },
    { part: 'people', verdict: 'create', rows: 4, troubled: 0 },
    { part: 'people', verdict: 'update', rows: 3, troubled: 0 },
    { part: 'people', verdict: 'problem', rows: 2, troubled: 2 },
  ],
  compared: [
    { measure: 'people', theirs: 99, ours: 90 },
    { measure: 'credit', theirs: 12_550, ours: 12_550 },
    { measure: 'gift_cards', theirs: 5000, ours: 4000 },
  ],
};

const answers: Schemas['SaidThere'] = {
  address: 'https://studio.example/hooks/answers/imp_1',
  has_key: false,
  hears_notices: true,
  last_at: null,
  places: { compared: 0, differ: 0 },
  clients: { compared: 0, differ: 0 },
  skipped: 0,
  unknown: 0,
  differences: [],
};

const unpractised: Schemas['Practice'] = {
  lines: [],
  differences: [],
  answers,
  next: null,
  time_zone: 'America/New_York',
  currency: 'USD',
};

const owner: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'company.edit', studio_id: null }],
};

const company = (state: Schemas['MerchantState']) => ({
  name: 'Harbour',
  default_language: 'en',
  brand: {},
  version: 1,
  merchants: [{ merchant_id: 'mer_1', name: 'Harbour', state }],
});

const shows = (known: Partial<Import> | null, more = {}, platform = {}) =>
  open(
    '/settings/import',
    {
      ...office,
      '/api/v1/me': owner,
      '/api/v1/company': company('setup'),
      '/api/v1/imports/one': { import: known && { ...fresh, ...known }, templates },
      '/api/v1/imports/start': { import_id: 'imp_1' },
      '/api/v1/imports/run': {},
      '/api/v1/imports/connect': {},
      '/api/v1/imports/disconnect': {},
      '/api/v1/imports/notices': {},
      '/api/v1/imports/names': {},
      '/api/v1/imports/practice': unpractised,
      '/api/v1/imports/practice/explain': {},
      '/api/v1/imports/cut-over': {},
      '/api/v1/imports/files/set': {},
      ...more,
    },
    platform,
  );

const isSent = (sent: ReturnType<typeof open>, path: string, input: unknown) =>
  waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: `/api/v1/imports/${path}`, input });
  });

const chosen = async (label: string): Promise<unknown> => {
  const field = await screen.findByLabelText(label);
  return field instanceof HTMLSelectElement ? field.value : null;
};

it('begins for a studio, and says where it comes from', async () => {
  const sent = shows(null);
  await type('Where you come from', 'arketa');
  await press('Begin');
  await isSent(sent, 'start', { studio_id: 'stu_1', source: 'arketa' });
});

it('begins nothing for a studio that takes bookings already', async () => {
  shows(null, { '/api/v1/company': company('live') });
  expect(await screen.findByText(/takes bookings already/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Begin' })).toBeNull();
});

it('asks what a file is about, with what it seems to be already chosen', async () => {
  const sent = shows({ files: [passes] });
  expect(await screen.findByText('Say what it is about.')).toBeTruthy();
  await press('What is in it: passes.csv');
  expect(await chosen('This file is about')).toBe('passes');
  expect(await chosen('Name of the pass or membership')).toBe('1');
  expect(screen.getAllByText('Remaining (7)')).toHaveLength(3);
  await type('Visits left', '2');
  await press('Save');
  await isSent(sent, 'files/set', {
    file_id: 'fil_1',
    layout: {
      part: 'passes',
      columns: { person_id: 0, product: 1, visits_left: 2 },
      writing: { days: 'day_first', decimals: 'point', country_code: null },
    },
  });
});

it('shows other columns when the file is about something else', async () => {
  shows({ files: [passes] });
  await press('What is in it: passes.csv');
  await type('This file is about', 'people');
  expect(await chosen('Client number')).toBe('0');
  expect(await chosen('Email')).toBe('');
  expect(screen.queryByLabelText('Visits left')).toBeNull();
  expect(screen.getByLabelText('Country code of phone numbers')).toBeTruthy();
});

it('takes a file away', async () => {
  const sent = shows({ files: [passes] });
  await press('Remove: passes.csv');
  await isSent(sent, 'files/set', { file_id: 'fil_1', layout: null });
});

it('says what is wrong with a file', async () => {
  const half = { ...passes, complete: false };
  const blank = { ...passes, file_id: 'fil_2', name: 'notes.csv', headers: [] };
  shows({ files: [half, blank], fault: 'unreadable_file' });
  expect(await screen.findByText(/Not all of this file arrived/)).toBeTruthy();
  expect(screen.getByText('There is no table in this file.')).toBeTruthy();
  expect(screen.getByRole('alert').textContent).toMatch(/could not be read to its end/);
  expect(screen.queryByRole('button', { name: /What is in it/ })).toBeNull();
});

it('sends a file, but no spreadsheet', async () => {
  const sent = shows(
    {},
    {
      '/api/v1/imports/files/start': { file_id: 'fil_9', part_bytes: 100, parts: 0 },
    },
  );
  await press('Add a file');
  await press('Send');
  expect(await screen.findByText('Choose a file first.')).toBeTruthy();
  const choose = async (name: string) => {
    const field = await screen.findByLabelText('File');
    fireEvent.change(field, { target: { files: [new File(['a'], name)] } });
    await press('Send');
  };
  await choose('clients.xlsx');
  expect(await screen.findByText(/This is no CSV file/)).toBeTruthy();
  expect(sent).toHaveLength(0);
  await choose('clients.csv');
  await isSent(sent, 'files/start', { import_id: 'imp_1', name: 'clients.csv', bytes: 1 });
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
});

it('gives our own templates', async () => {
  const saved: string[][] = [];
  shows({}, {}, { saveText: (text: string, name: string) => saved.push([text, name]) });
  await press('Our own templates');
  await press('Passes');
  expect(saved).toEqual([['\uFEFFperson_id,product,visits_left\r\n', 'passes.csv']]);
});

it('reads the files, and asks how the old system counts', async () => {
  const sent = shows({ files: [{ ...passes, layout: passes.likely ?? null }] });
  expect(await screen.findByText('Passes · ready to be read')).toBeTruthy();
  await type('Is a visit taken off the pass when a class is booked?', 'no');
  await press('Read the files');
  await isSent(sent, 'run', {
    import_id: 'imp_1',
    work: 'read',
    visits_taken_when_booked: false,
  });
});

it('only shows what goes on while it works', async () => {
  shows({
    ...names,
    busy: 'checking',
    files: [{ ...passes, read: true, layout: passes.likely ?? null }],
  });
  expect(await screen.findByText(/Every row is being looked at/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Add a file' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Save the names' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Take all of it back' })).toBeNull();
});

it('decides about names, and sends only what is new', async () => {
  const sent = shows(names);
  expect(await chosen('Flow')).toBe('svc_1');
  expect(screen.getByText('Bring the classes over without it')).toBeTruthy();
  await type('Bo L.', 'leave_out');
  await press('Save the names');
  await isSent(sent, 'names', {
    import_id: 'imp_1',
    names: [
      { kind: 'service', plain: 'flow', decision: 'ours', our_id: 'svc_1' },
      { kind: 'staff', plain: 'bo l', decision: 'leave_out', our_id: null },
    ],
  });
});

it('shows what comes over, and what both systems say', async () => {
  shows(applied);
  await press('What comes over');
  const people = await screen.findByRole('row', { name: /^Clients 7 0 90 0 0 2$/ });
  expect(people).toBeTruthy();
  expect(screen.getByRole('row', { name: 'Clients 99 90 -9' })).toBeTruthy();
  expect(screen.getByRole('row', { name: 'Credit $125.50 $125.50 0' })).toBeTruthy();
  expect(screen.getByRole('row', { name: 'Gift cards $50.00 $40.00 -$10.00' })).toBeTruthy();
});

it('shows the rows to look at, a page at a time', async () => {
  const row = (id: string, said: Record<string, string>) => ({
    outside_id: id,
    verdict: 'problem',
    said,
    troubles: [{ kind: 'unreadable', field: 'born_on' }],
  });
  shows(applied, {
    '/api/v1/imports/rows?import_id=imp_1&part=people': {
      items: [row('1', { given_name: 'Eve', born_on: 'yesterday' })],
      next: '1',
    },
    '/api/v1/imports/rows?import_id=imp_1&part=people&after=1': { items: [row('2', {})] },
  });
  await press('What comes over');
  await press('Look at: Clients');
  expect(await screen.findByText('Eve')).toBeTruthy();
  expect(screen.getByText('Birth date: cannot be read')).toBeTruthy();
  await press('More');
  expect(await screen.findByText('2')).toBeTruthy();
});

it('brings it over, and takes it back, after it said what that does', async () => {
  const sent = shows({ counts: applied.counts ?? [] });
  await press('Bring it over');
  expect(await screen.findByText(/Nobody is charged or gets an email/)).toBeTruthy();
  await pressLast('Bring it over');
  await isSent(sent, 'run', { work: 'apply', visits_taken_when_booked: null });
  await press('Take all of it back');
  await pressLast('Take all of it back');
  await isSent(sent, 'run', { work: 'undo' });
});

it('says how much will be taken away before it does it', async () => {
  const gone = { part: 'bookings' as const, verdict: 'gone' as const, rows: 3, troubled: 0 };
  shows({ state: 'applied', counts: [gone] });
  await press('What comes over');
  expect(await screen.findByRole('row', { name: 'Bookings to come 0 3 0 0 0 0' })).toBeTruthy();
  await press('Bring the changes over');
  expect(await screen.findByText(/^3 rows are not in the old system any more/)).toBeTruthy();
});

it('can be taken back while a step does not work', async () => {
  const sent = shows({ busy: 'applying', fault: 'a stored value is wrong' });
  expect(await screen.findByText(/The last step did not work/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Bring it over' })).toBeNull();
  await press('Take all of it back');
  await pressLast('Take all of it back');
  await isSent(sent, 'run', { work: 'undo' });
});

it('gives up only the step once something runs here', async () => {
  const sent = shows({ ...applied, live: true, busy: 'reading', fault: 'a stored value is wrong' });
  await press('Give this step up');
  await pressLast('Give this step up');
  await isSent(sent, 'run', { work: 'stop' });
  expect(screen.queryByRole('button', { name: 'Take all of it back' })).toBeNull();
});

it('changes over with the day of the last charge and a note', async () => {
  const sent = shows(applied);
  await press('Change over');
  await type('Since when the old system charges nobody', '2027-01-04');
  fireEvent.change(screen.getByLabelText('Why what differs may stay so'), {
    target: { value: 'Two left long ago' },
  });
  await pressLast('Change over');
  await isSent(sent, 'cut-over', {
    import_id: 'imp_1',
    autopay_off_on: '2027-01-04',
    note: 'Two left long ago',
    lines: ['workshops', 'private_sessions', 'classes'],
  });
});

it('lets the first bills go out after the move', async () => {
  const sent = shows({ state: 'moved', bills_wait: true });
  await press('Let the bills go out');
  await pressLast('Let the bills go out');
  await isSent(sent, 'run', { work: 'start_billing' });
  expect(screen.queryByRole('button', { name: 'Take all of it back' })).toBeNull();
});

it('asks members without a card for one, only after the move', async () => {
  shows({ ...applied, cards: { missing: 3, asked_at: null, taken: true } });
  expect(await screen.findByText(/3 members have no card here/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Ask them for a card' })).toBeNull();
  cleanup();
  const sent = shows({
    state: 'moved',
    bills_wait: true,
    cards: { missing: 1, asked_at: '2027-01-05T15:00:00Z', taken: true },
  });
  expect(await screen.findByText(/One member has no card here/)).toBeTruthy();
  expect(screen.getByText(/They were asked/)).toBeTruthy();
  await press('Ask them for a card');
  await pressLast('Ask them for a card');
  await isSent(sent, 'run', { work: 'ask_for_cards' });
});

it('says what is missing before a card can be kept', async () => {
  shows({ state: 'moved', bills_wait: true, cards: { missing: 2, asked_at: null, taken: false } });
  expect(await screen.findByText(/Connect the studio's Stripe account first/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Ask them for a card' })).toBeNull();
});

const notices = {
  address: 'https://studio.example.com/hooks/old/con_1',
  has_key: false,
  last_at: null,
  compared: 0,
  differed: 0,
  unheard: 0,
  unread: 0,
  unread_fields: [],
  is_quiet: false,
};

const connected: Partial<Import> = {
  direct: 'open',
  account: { site: '-99', needs_sign_in: false, notices },
};

it('connects the old system', async () => {
  const sent = shows({ direct: 'open' });
  expect(await screen.findByText('Read Mindbody without files')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Read it' })).toBeNull();
  await press('Connect');
  await type("The studio's number there", '-99');
  await type('Sign-in of someone on the staff there', 'reader@example.com');
  await type('Their password there', 'a-long-password');
  await type('Country code of phone numbers', '1');
  await pressLast('Connect');
  await isSent(sent, 'connect', {
    import_id: 'imp_1',
    site: '-99',
    user: 'reader@example.com',
    password: 'a-long-password',
    country_code: '1',
  });
});

it('reads it for the first time, and later only what is new', async () => {
  let sent = shows(connected);
  await press('Read it');
  await isSent(sent, 'run', { import_id: 'imp_1', work: 'fetch' });
  expect(screen.queryByRole('button', { name: 'Read everything again' })).toBeNull();
  cleanup();
  sent = shows({ ...connected, fetched_at: '2027-01-05T15:00:00Z' });
  expect(await screen.findByText(/^Last read: /)).toBeTruthy();
  await press('Read what is new');
  await isSent(sent, 'run', { work: 'fetch' });
  await press('Read everything again');
  await isSent(sent, 'run', { work: 'fetch_all' });
  await press('Disconnect');
  await pressLast('Disconnect');
  await isSent(sent, 'disconnect', { import_id: 'imp_1' });
});

it('shows how far a reading is', async () => {
  shows({ ...connected, busy: 'fetching', asked: 42 });
  expect(await screen.findByText(/The old system is being read/)).toBeTruthy();
  expect(screen.getByText('42 questions asked.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Read it' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Disconnect' })).toBeTruthy();
});

it('says what a person has to do before it goes on', async () => {
  const account = { site: '-99', needs_sign_in: true, notices };
  shows({ direct: 'open', account, fault: 'signed_out_there' });
  const alert = await screen.findByRole('alert');
  expect(alert.textContent).toMatch(/does not take our sign-in any more/);
  expect(screen.queryByRole('button', { name: 'Read it' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Connect again' })).toBeTruthy();
  cleanup();
  shows({ direct: 'needs_key' });
  const enter = await screen.findByRole('link', { name: 'Enter the key' });
  expect(enter.getAttribute('href')).toBe('/settings/variables#MINDBODY_APP_KEY');
  expect(screen.queryByRole('button', { name: 'Connect' })).toBeNull();
});

const withNotices = (
  more: Partial<Schemas['OldNotices']>,
  needsSignIn = false,
): Partial<Import> => ({
  direct: 'open',
  account: { site: '-99', needs_sign_in: needsSignIn, notices: { ...notices, ...more } },
});

it('shows where notices go, and takes the signature key', async () => {
  const sent = shows(withNotices({}, true));
  expect(await screen.findByRole('heading', { name: 'Bookings at once', level: 3 })).toBeTruthy();
  expect(screen.getByText(notices.address)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Copy the address' })).toBeTruthy();
  expect(screen.getByText(/classRosterBooking\.created/)).toBeTruthy();
  expect(screen.getByText(/classRosterBooking\.cancelled/)).toBeTruthy();
  expect(screen.getByText(/classRosterBookingStatus\.updated/)).toBeTruthy();
  expect(screen.getByText(/shown there only once/)).toBeTruthy();
  await press('Enter the signature key');
  await type('Signature key', 'a-made-up-signing-key');
  await pressLast('Enter the signature key');
  await isSent(sent, 'notices', {
    import_id: 'imp_1',
    key: 'a-made-up-signing-key',
  });
});

it('shows the last notice, and what was compared', async () => {
  shows(withNotices({ has_key: true, last_at: '2027-01-05T15:00:00Z', compared: 3, differed: 1 }));
  expect(await screen.findByText(/^Last notice: /)).toBeTruthy();
  expect(
    screen.getByText('3 bookings and cancels compared, one went differently here.'),
  ).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Enter the signature key' })).toBeNull();
  cleanup();
  shows(withNotices({ has_key: true, compared: 1 }));
  expect(await screen.findByText('No notice came yet.')).toBeTruthy();
  expect(screen.getByText('One booking or cancel compared, 0 went differently here.')).toBeTruthy();
});

it('changes the key', async () => {
  const sent = shows(withNotices({ has_key: true }));
  await press('Change the key');
  await type('Signature key', 'another-signing-key');
  await pressLast('Change the key');
  await isSent(sent, 'notices', { import_id: 'imp_1', key: 'another-signing-key' });
});

it('says when notices are unheard, unread or quiet', async () => {
  shows(
    withNotices({
      has_key: true,
      unheard: 2,
      unread: 1,
      unread_fields: ['bookingId', 'classId'],
      is_quiet: true,
    }),
  );
  expect(
    await screen.findByText('2 new bookings came without a notice, so they are not compared.'),
  ).toBeTruthy();
  expect(
    screen.getByText('One notice could not be read. Fields: bookingId, classId.'),
  ).toBeTruthy();
  expect(screen.getByRole('alert').textContent).toMatch(/No notice came for two days/);
});

it('stops listening to notices', async () => {
  const sent = shows(withNotices({ has_key: true }));
  await press('Stop listening');
  expect(await screen.findByText(/We forget the key and stop listening/)).toBeTruthy();
  await pressLast('Stop listening');
  await isSent(sent, 'notices', { import_id: 'imp_1', key: null });
});

it('changes over with one line of business, and goes on with the others', async () => {
  const sent = shows(applied);
  await press('Change over');
  fireEvent.click(screen.getByLabelText(/^Private sessions/));
  fireEvent.click(screen.getByLabelText(/^Classes, with/));
  await pressLast('Change over');
  await isSent(sent, 'cut-over', { lines: ['workshops'], autopay_off_on: null });
});

it('says what still follows, and takes nothing back once a part runs here', async () => {
  shows({ ...applied, live: true, follows: ['classes'], bills_wait: true });
  expect(await screen.findByText(/You changed over in part/)).toBeTruthy();
  expect(screen.getByText(/still follow the old system.*: Classes, with/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Take all of it back' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Let the bills go out' })).toBeTruthy();
  await press('Change over');
  expect(screen.queryByLabelText(/^Workshops/)).toBeNull();
});

const difference: Schemas['PracticeDifference'] = {
  question: 'booking',
  part: 'bookings',
  outside_id: '4711',
  line: 'classes',
  person_id: 'per_5',
  person_name: 'Eve Hill',
  service_name: 'Flow',
  starts_at: '2027-01-06T23:00:00Z',
  at: '2027-01-05T13:15:00Z',
  theirs: { type: 'booked', paid_with: { name: { en: 'Ten classes' }, last_day: '2027-03-01' } },
  ours: { type: 'refused', why: 'full' },
  note: null,
  noted_by: null,
};

it('shows what would have gone differently here, and keeps why that is fine', async () => {
  const practised: Schemas['Practice'] = {
    ...unpractised,
    lines: [
      {
        line: 'classes',
        asked: 40,
        differ: 3,
        unexplained: 2,
        since: '2027-01-02T15:00:00Z',
        last_unexplained_at: null,
      },
    ],
    differences: [
      difference,
      {
        ...difference,
        question: 'bill',
        part: 'memberships',
        service_name: null,
        starts_at: null,
        theirs: { type: 'next_bill', on: '2027-02-19', amount: cents(15_500) },
        ours: { type: 'next_bill', on: '2027-02-20', amount: cents(15_500) },
        note: 'They moved the day',
      },
    ],
    next: '1799240100000 4711',
  };
  const sent = shows(applied, { '/api/v1/imports/practice': practised });
  expect(
    await screen.findByText(/Eve Hill · booked Jan 5, 2027, 8:15.* · Flow, Jan 6/),
  ).toBeTruthy();
  expect(screen.getByText(/paid with Ten classes \(until March 1, 2027\)/)).toBeTruthy();
  expect(screen.getByText(/because it is full/)).toBeTruthy();
  expect(screen.getByText(/next bill of \$155\.00 on February 20, 2027/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Older ones' })).toBeTruthy();
  await press('Say why it is fine: Eve Hill, booked');
  fireEvent.change(screen.getByLabelText('Why it is fine'), {
    target: { value: 'The front desk booked it' },
  });
  await press('Save the note');
  await isSent(sent, 'practice/explain', {
    import_id: 'imp_1',
    question: 'booking',
    part: 'bookings',
    outside_id: '4711',
    note: 'The front desk booked it',
  });
});

it('shows what the website was told, and makes a key for it', async () => {
  const sent = shows(applied, {
    '/api/v1/imports/answer-key': { key: 'oak.made', address: answers.address },
  });
  expect(
    await screen.findByRole('heading', { name: 'What your website was told', level: 3 }),
  ).toBeTruthy();
  expect(screen.getByText(/places left in a class/)).toBeTruthy();
  await press('Make a key');
  expect(await screen.findByText('oak.made')).toBeTruthy();
  expect(screen.getByText(answers.address)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Copy the address' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Copy the key' })).toBeTruthy();
  expect(screen.getByText(/shown only this once/)).toBeTruthy();
  expect(screen.getByText(/secrets of the server, never in a page/)).toBeTruthy();
  expect(screen.getByText(/Openmind-Answer-Key/)).toBeTruthy();
  await isSent(sent, 'answer-key', { import_id: 'imp_1' });
});

it('shows the last answer, what was compared and what still waits', async () => {
  shows(applied, {
    '/api/v1/imports/practice': {
      ...unpractised,
      answers: {
        ...answers,
        has_key: true,
        last_at: '2027-01-05T14:30:00Z',
        places: { compared: 3, differ: 2 },
        clients: { compared: 1, differ: 1 },
        skipped: 2,
        unknown: 1,
      },
    },
  });
  expect(await screen.findByText(/^Last answer: /)).toBeTruthy();
  expect(screen.getByText('3 classes compared, 2 differ now.')).toBeTruthy();
  expect(screen.getByText('1 client compared, 1 differs now.')).toBeTruthy();
  expect(
    screen.getByText(/2 answers were not compared because something was still to be read/),
  ).toBeTruthy();
  expect(screen.getByText(/One answer named a class or client that we do not know/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Make a new key' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'End the key' })).toBeTruthy();
  cleanup();
  shows(applied, {
    '/api/v1/imports/practice': {
      ...unpractised,
      answers: {
        ...answers,
        has_key: true,
        places: { compared: 1, differ: 0 },
        clients: { compared: 1, differ: 0 },
      },
    },
  });
  expect(await screen.findByText('No answer came yet.')).toBeTruthy();
  expect(screen.getByText('1 class compared, 0 differ now.')).toBeTruthy();
  expect(screen.getByText('1 client compared, 0 differ now.')).toBeTruthy();
});

it('asks to set up the old notices before trusting the answers', async () => {
  shows(applied, {
    '/api/v1/imports/practice': {
      ...unpractised,
      answers: {
        ...answers,
        has_key: true,
        hears_notices: false,
      },
    },
  });
  expect(
    await screen.findByText(
      'Set up the notices of the old system above first. Without them, a booking made since the last daily reading shows as a difference.',
    ),
  ).toBeTruthy();
});

const answerDifference = (
  about: Schemas['SaidAbout'],
  theirs: Schemas['SaidSide'],
  ours: Schemas['SaidSide'],
): Schemas['SaidDifference'] => ({
  about,
  at: '2027-01-05T14:00:00Z',
  since: '2027-01-05T13:15:00Z',
  theirs,
  ours,
});

it('shows differences of places and of clients, saying only what differs', async () => {
  shows(applied, {
    '/api/v1/imports/practice': {
      ...unpractised,
      answers: {
        ...answers,
        has_key: true,
        differences: [
          answerDifference(
            { type: 'class', name: 'Flow', starts_at: '2027-01-06T23:00:00Z' },
            { type: 'places', left: 5 },
            { type: 'places', left: 12 },
          ),
          answerDifference(
            { type: 'client', person_id: 'per_5', person_name: 'Eve Hill' },
            {
              type: 'client',
              classes: ['7', '8'],
              passes: [
                { pass_id: '55', left: 6 },
                { pass_id: '56', left: null },
              ],
            },
            {
              type: 'client',
              classes: ['7', '9'],
              passes: [
                { pass_id: '55', left: 4 },
                { pass_id: '57', left: null },
              ],
            },
          ),
        ],
      },
    },
  });
  expect(await screen.findByText(/Flow, Jan 6, 2027, 6:00.*since Jan 5, 2027, 8:15/)).toBeTruthy();
  expect(screen.getByText('Old system: 5 places left')).toBeTruthy();
  expect(screen.getByText('Here: 12 places left')).toBeTruthy();
  expect(screen.getByText(/Eve Hill · since Jan 5, 2027, 8:15/)).toBeTruthy();
  expect(
    screen.getByText(/^Old system: Class 8, Pass 55: 6 visits left, Pass 56: without a limit$/),
  ).toBeTruthy();
  expect(
    screen.getByText(/^Here: Class 9, Pass 55: 4 visits left, Pass 57: without a limit$/),
  ).toBeTruthy();
});

it('makes a new key and ends it, after saying what that does', async () => {
  const sent = shows(applied, {
    '/api/v1/imports/practice': {
      ...unpractised,
      answers: { ...answers, has_key: true },
    },
    '/api/v1/imports/answer-key': { key: 'oak.new', address: answers.address },
    '/api/v1/imports/answer-key/end': {},
  });
  await press('Make a new key');
  expect(await screen.findByText(/The old one stops at once/)).toBeTruthy();
  await pressLast('Make a new key');
  await isSent(sent, 'answer-key', { import_id: 'imp_1' });
  expect(await screen.findByText('oak.new')).toBeTruthy();
  await press('End the key');
  expect(await screen.findByText(/may no longer pass on/)).toBeTruthy();
  await pressLast('End the key');
  await isSent(sent, 'answer-key/end', { import_id: 'imp_1' });
  expect(await screen.findByRole('button', { name: 'Make a key' })).toBeTruthy();
});

it('shows one stage at a time, and lets one look back', async () => {
  const files = [{ ...passes, read: true, layout: passes.likely ?? null }];
  shows({ ...names, files });
  expect(await screen.findByRole('button', { name: 'Save the names' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Add a file' })).toBeNull();
  expect(screen.getByText('Names').getAttribute('aria-current')).toBe('step');
  // Nothing was brought over yet, so there is nothing to compare.
  expect(screen.queryByRole('button', { name: 'Changing over' })).toBeNull();
  await press('Your files');
  expect(await screen.findByRole('button', { name: 'Add a file' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Save the names' })).toBeNull();
});
