// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const signedForm = (form_answer_id: string, signed_name: string) => ({
  form_answer_id,
  form_id: 'frm_1',
  kind: 'waiver',
  title: { en: 'Waiver' },
  signed_at: '2027-01-04T15:00:00Z',
  on_paper: false,
  counts: true,
  expires_at: null,
  signed_name,
});

const filled = (signed_name: string) => ({
  content: { fields: [] },
  answers: {},
  hidden: [],
  kind: 'waiver',
  by_guardian: false,
  on_paper: false,
  signed_at: '2027-01-04T15:00:00Z',
  signed_name,
});

const child = {
  person_id: 'per_2',
  given_name: 'Eli',
  family_name: 'Diaz',
  can_book: true,
  can_pay: true,
};

const childAnswers = {
  '/api/v1/me/bookings?person_id=per_2': { items: [{ booking_id: 'bkg_child' }] },
  '/api/v1/me/passes?person_id=per_2': { items: [] },
  '/api/v1/me/memberships?person_id=per_2': { items: [] },
  '/api/v1/me/orders?person_id=per_2': { items: [] },
  '/api/v1/me/places?person_id=per_2': { items: [] },
  '/api/v1/me/requests?person_id=per_2': { items: [] },
  '/api/v1/me/standing-times?person_id=per_2': { items: [] },
  '/api/v1/me/reminders?person_id=per_2': { hours_before: null },
  '/api/v1/me/forms?person_id=per_2': {
    signed: [signedForm('ans_2', 'Eli Diaz')],
    to_sign: [],
  },
  '/api/v1/me/forms/one?form_answer_id=ans_2': filled('Eli Diaz'),
};

const answers = {
  '/api/v1/me': ana,
  '/api/v1/me/family': { items: [child] },
  '/api/v1/me/bookings': { items: [{ booking_id: 'bkg_own' }] },
  '/api/v1/me/forms': { signed: [signedForm('ans_1', 'Ana Diaz')], to_sign: [] },
  '/api/v1/me/forms/one?form_answer_id=ans_1': filled('Ana Diaz'),
  '/api/v1/me/places': { items: [] },
  '/api/v1/me/requests': { items: [] },
  '/api/v1/me/standing-times': { items: [] },
  '/api/v1/me/favorites': { keys: ['your-bookings'] },
  '/api/v1/me/reminders': { hours_before: 2 },
  ...childAnswers,
};

it('downloads my data and that of the child I look after as one JSON file', async () => {
  const saved: { name: string; file: Blob }[] = [];
  open('/account', answers, {
    saveFile: (file, name) => {
      saved.push({ name, file });
    },
  });
  await press('Download my data');
  expect((await screen.findByText('Saved.')).getAttribute('role')).toBe('status');
  expect(saved).toHaveLength(1);
  const [one] = saved;
  if (one === undefined) {
    throw new Error('no file');
  }
  expect(one.name).toBe('my-data-2027-01-05.json');
  const data: unknown = JSON.parse(await one.file.text());
  expect(data).toMatchObject({
    me: { person_id: 'per_1', given_name: 'Ana' },
    family: { items: [{ person_id: 'per_2', given_name: 'Eli' }] },
    bookings: { items: [{ booking_id: 'bkg_own' }] },
    favorites: { keys: ['your-bookings'] },
    forms: { signed: [{ filled: { signed_name: 'Ana Diaz' } }] },
    people: {
      per_2: {
        bookings: { items: [{ booking_id: 'bkg_child' }] },
        forms: { signed: [{ filled: { signed_name: 'Eli Diaz' } }] },
        reminders: { hours_before: null },
      },
    },
  });
  expect(screen.getByText(/last visits and your last 50 orders/)).toBeTruthy();
});

it('saves nothing when a part cannot be read, and says why', async () => {
  const saved: string[] = [];
  open(
    '/account',
    { ...answers, '/api/v1/me/orders': refused('unavailable') },
    {
      saveFile: (_file, name) => {
        saved.push(name);
      },
    },
  );
  await press('Download my data');
  expect((await screen.findByRole('alert')).textContent).not.toBe('');
  expect(saved).toEqual([]);
  expect(screen.queryByText('Saved.')).toBeNull();
});

it('erases my data with my typed name and signs me out', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/me/erasure': { unsettled: [] },
    '/api/v1/me/erase': {},
  });
  await press('Delete my data');
  await type('Type Ana Diaz to confirm', 'Ana Diaz');
  await press('Delete for good');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Delete my data' })).toBeNull();
  });
  expect(sent.map(({ path, input }) => ({ path, input }))).toContainEqual({
    path: '/api/v1/me/erase',
    input: { typed_name: 'Ana Diaz' },
  });
});
