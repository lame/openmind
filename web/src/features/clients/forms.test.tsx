// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const FORMS = '/api/v1/people/forms?studio_id=stu_1&person_id=per_5';
const ONE = '/api/v1/people/forms/one?studio_id=stu_1&form_answer_id=fan_1';
const REMOVE = '/api/v1/people/forms/scan/remove';

const desk: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'people.view' },
    { permission: 'people.edit' },
    { permission: 'schedule.view', studio_id: 'stu_1' },
    { permission: 'bookings.edit', studio_id: 'stu_1' },
    { permission: 'people.sensitive', studio_id: 'stu_1' },
  ],
};

const eve: Schemas['PersonRecord'] = {
  person_id: 'per_5',
  details: {
    given_name: 'Eve',
    family_name: 'Hill',
    pronouns: '',
    born_on: null,
    language: 'en',
  },
  archived: false,
  is_staff: false,
  contacts: [],
  guardians: [],
  dependents: [],
  tag_ids: [],
  levels: [],
  version: 1,
};

const base = {
  ...office,
  '/api/v1/me': desk,
  '/api/v1/people/one': eve,
  '/api/v1/people/forms/scan': { form_answer_id: 'fan_1', pages: 1 },
};

const missing: Schemas['MissingForm'] = {
  form_id: 'frm_1',
  edition: 2,
  kind: 'waiver',
  title: { en: 'Waiver' },
  before: '2027-01-05T14:30:00Z',
};

const signed = (more: Partial<Schemas['SignedForm']> = {}): Schemas['SignedForm'] => ({
  counts: true,
  form_id: 'frm_1',
  kind: 'waiver',
  on_paper: false,
  pages: 0,
  signed_at: '2027-01-05T13:00:00Z',
  title: { en: 'Waiver' },
  form_answer_id: 'fan_1',
  ...more,
});

const withForms = (
  forms: Partial<Schemas['ClientForms']>,
  extra: Readonly<Record<string, unknown>> = {},
) => ({
  ...base,
  [FORMS]: { missing: [], signed: [], ...forms },
  ...extra,
});

const choose = (...files: readonly File[]) => {
  const field = screen.getByLabelText('Or choose pictures or PDFs from this device');
  Object.defineProperty(field, 'files', { value: files, configurable: true });
  fireEvent.change(field);
};

const scans = (sent: ReturnType<typeof open>) =>
  sent.filter(({ path }) => path.startsWith('/api/v1/people/forms/scan?'));

const queryOf = (path: string): [string, string][] => [
  ...new URLSearchParams(path.split('?')[1] ?? '').entries(),
];

const closed = async () => {
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
};

const filled = (more: Partial<Schemas['FilledForm']> = {}): Schemas['FilledForm'] => ({
  kind: 'waiver',
  content: {
    copy: { en: { title: 'Waiver', text: 'I agree to the rules.' } },
    questions: [],
  },
  answers: null,
  hidden: [],
  by_guardian: false,
  on_paper: false,
  pages: [],
  pages_hidden: false,
  signed_at: '2027-01-05T13:00:00Z',
  signed_name: null,
  ...more,
});

it('scans a missing form, sending its person, form and edition', async () => {
  const sent = open('/clients/per_5?part=about', withForms({ missing: [missing] }));
  await press('Scan the paper: Waiver');
  choose(new File(['pdf!'], 'waiver.pdf', { type: 'application/pdf' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['person_id', 'per_5'],
    ['form_id', 'frm_1'],
    ['edition', '2'],
    ['sizes', '4'],
  ]);
});

it('shows a signed paper without pages as missing, and scans it by its id', async () => {
  const sent = open(
    '/clients/per_5?part=about',
    withForms({ signed: [signed({ on_paper: true, pages: 0 })] }),
  );
  expect(await screen.findByText(/Scan missing/)).toBeTruthy();
  await press('Scan the paper: Waiver');
  expect(screen.queryByRole('button', { name: 'Scan later: Waiver' })).toBeNull();
  choose(new File(['pdf!'], 'waiver.pdf', { type: 'application/pdf' }));
  await screen.findByText('1 page');
  await press('Keep 1 page: Waiver');
  await closed();
  const requests = scans(sent);
  expect(requests).toHaveLength(1);
  expect(queryOf(requests[0]?.path ?? '')).toEqual([
    ['studio_id', 'stu_1'],
    ['form_answer_id', 'fan_1'],
    ['sizes', '4'],
  ]);
});

it('says how many pages a signed paper has, and adds to them', async () => {
  open('/clients/per_5?part=about', withForms({ signed: [signed({ on_paper: true, pages: 2 })] }));
  expect(await screen.findByText(/2 pages/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Add pages: Waiver' })).toBeTruthy();
});

it('opens a signed waiver with its text, signature and guardian', async () => {
  open(
    '/clients/per_5?part=about',
    withForms(
      { signed: [signed()] },
      {
        [ONE]: filled({
          by_guardian: true,
          signed_name: 'Eve Hill',
        }),
      },
    ),
  );
  await press('Open: Waiver');
  const dialog = within(await screen.findByRole('dialog'));
  expect(await dialog.findByText('I agree to the rules.')).toBeTruthy();
  expect(dialog.getByText('Eve Hill')).toBeTruthy();
  expect(dialog.getByText('Someone who looks after them signed it.')).toBeTruthy();
  expect(dialog.getByText('Name typed as signature')).toBeTruthy();
  expect(dialog.getByText('When')).toBeTruthy();
  expect(dialog.queryByText('Any injury?')).toBeNull();
});

it('opens the questions and their answers in words', async () => {
  const form = filled({
    kind: 'intake',
    content: {
      copy: { en: { title: 'Intake', text: 'Tell us about you.' } },
      questions: [
        {
          key: 'injury',
          ask: { en: 'Any injury?' },
          kind: { type: 'yes_no' },
          required: true,
          sensitive: false,
        },
        {
          key: 'goal',
          ask: { en: 'Your goal' },
          kind: { type: 'text' },
          required: false,
          sensitive: false,
        },
        {
          key: 'from',
          ask: { en: 'How did you find us?' },
          kind: { type: 'one_of', options: [{ en: 'A friend' }, { en: 'Online' }] },
          required: false,
          sensitive: false,
        },
        {
          key: 'other',
          ask: { en: 'Anything else?' },
          kind: { type: 'text' },
          required: false,
          sensitive: false,
        },
        {
          key: 'secret',
          ask: { en: 'How is your health?' },
          kind: { type: 'text' },
          required: false,
          sensitive: true,
        },
      ],
    },
    answers: {
      injury: { type: 'yes_no', yes: false },
      goal: { type: 'text', text: 'To stretch' },
      from: { type: 'one_of', option: 1 },
      secret: { type: 'text', text: 'Private' },
    },
    hidden: ['secret'],
  });
  open(
    '/clients/per_5?part=about',
    withForms({ signed: [signed({ kind: 'intake', title: { en: 'Intake' } })] }, { [ONE]: form }),
  );
  await press('Open: Intake');
  const dialog = within(await screen.findByRole('dialog'));
  expect(await dialog.findByText('Tell us about you.')).toBeTruthy();
  expect(dialog.getByText('Any injury?')).toBeTruthy();
  expect(dialog.getByText('No')).toBeTruthy();
  expect(dialog.getByText('Your goal')).toBeTruthy();
  expect(dialog.getByText('To stretch')).toBeTruthy();
  expect(dialog.getByText('How did you find us?')).toBeTruthy();
  expect(dialog.getByText('Online')).toBeTruthy();
  expect(dialog.getByText('Anything else?')).toBeTruthy();
  expect(dialog.getByText('No answer')).toBeTruthy();
  expect(dialog.getByText('How is your health?')).toBeTruthy();
  expect(dialog.getByText('You can’t see this answer.')).toBeTruthy();
  expect(dialog.queryByText('Private')).toBeNull();
});

it('opens a paper with a picture and a PDF', async () => {
  open(
    '/clients/per_5?part=about',
    withForms(
      { signed: [signed({ on_paper: true, pages: 2 })] },
      {
        [ONE]: filled({
          on_paper: true,
          pages: [
            { address: '/api/v1/media/page-1', is_pdf: false },
            { address: '/api/v1/media/waiver.pdf', is_pdf: true },
          ],
        }),
      },
    ),
  );
  await press('Open: Waiver');
  const dialog = within(await screen.findByRole('dialog'));
  expect(await dialog.findByText('It was signed on paper.')).toBeTruthy();
  const picture = await dialog.findByRole('img', { name: 'Page 1 of 2' });
  expect(picture.getAttribute('src')).toBe('/api/v1/media/page-1');
  expect(picture.closest('a')?.getAttribute('href')).toBe('/api/v1/media/page-1');
  const link = dialog.getByRole('link', {
    name: 'Page 2 of 2: a PDF, opens in a new tab',
  });
  expect(link.getAttribute('href')).toBe('/api/v1/media/waiver.pdf');
  expect(link.getAttribute('target')).toBe('_blank');
});

it('says when the pages are hidden, and shows no picture', async () => {
  open(
    '/clients/per_5?part=about',
    withForms(
      { signed: [signed({ on_paper: true, pages: 1 })] },
      { [ONE]: filled({ on_paper: true, pages_hidden: true }) },
    ),
  );
  await press('Open: Waiver');
  const dialog = within(await screen.findByRole('dialog'));
  expect(
    await dialog.findByText(
      'There is a scan, but you can’t see it, because a question on it is private.',
    ),
  ).toBeTruthy();
  expect(dialog.queryByRole('img')).toBeNull();
});

it('removes a scan, and says whether they never signed it', async () => {
  const sent = open(
    '/clients/per_5?part=about',
    withForms({ signed: [signed({ on_paper: true, pages: 2 })] }, { [REMOVE]: {} }),
  );
  await press('Remove the scan: Waiver');
  expect(sent).toEqual([]);
  expect(screen.getByText('The pages can’t come back after that.')).toBeTruthy();
  await press('Remove the scan');
  await closed();
  expect(sent.map(({ input }) => input)).toEqual([
    { studio_id: 'stu_1', form_answer_id: 'fan_1', never_signed: false },
  ]);
  await press('Remove the scan: Waiver');
  fireEvent.click(await screen.findByLabelText('They never signed it. Ask them again.'));
  expect(sent).toHaveLength(1);
  await press('Remove the scan');
  await closed();
  expect(sent.map(({ input }) => input)).toEqual([
    { studio_id: 'stu_1', form_answer_id: 'fan_1', never_signed: false },
    { studio_id: 'stu_1', form_answer_id: 'fan_1', never_signed: true },
  ]);
});

it('takes back a signature that was noted for the wrong client, without a scan', async () => {
  const paper = signed({ on_paper: true });
  const sent = open('/clients/per_5?part=about', withForms({ signed: [paper] }, { [REMOVE]: {} }));
  await press('Take back the signature: Waiver');
  expect(screen.getByText('They are asked for this form again.')).toBeTruthy();
  await press('Take back the signature');
  await closed();
  expect(screen.queryByRole('button', { name: 'Remove the scan: Waiver' })).toBeNull();
  expect(sent.filter(({ path }) => path === REMOVE).map(({ input }) => input)).toEqual([
    { studio_id: 'stu_1', form_answer_id: 'fan_1', never_signed: true },
  ]);
});

it('hides the scan and removal buttons for those who may not do them', async () => {
  const me: Schemas['Me'] = {
    ...ana,
    permissions: [
      { permission: 'people.view' },
      { permission: 'people.edit' },
      { permission: 'schedule.view', studio_id: 'stu_1' },
    ],
  };
  open(
    '/clients/per_5?part=about',
    withForms(
      {
        missing: [missing],
        signed: [signed({ on_paper: true, pages: 2 })],
      },
      { '/api/v1/me': me },
    ),
  );
  expect(await screen.findByRole('button', { name: 'Open: Waiver' })).toBeTruthy();
  expect(
    screen.queryByRole('button', { name: /Scan the paper|Add pages|Remove the scan|Take back/ }),
  ).toBeNull();
});

it('opens a signed form in Spanish', async () => {
  open('/clients/per_5?part=about', withForms({ signed: [signed()] }, { [ONE]: filled() }), {
    language: 'es',
  });
  await press('Abrir: Waiver');
  const dialog = within(await screen.findByRole('dialog'));
  expect(await dialog.findByText('Cuándo')).toBeTruthy();
});
