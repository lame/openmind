// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const dee: Schemas['PersonRecord'] = {
  person_id: 'per_5',
  details: { given_name: 'Dee', family_name: 'Moss', pronouns: '', born_on: null, language: null },
  archived: false,
  is_staff: false,
  contacts: [],
  guardians: [],
  dependents: [],
  tag_ids: [],
  levels: [],
  version: 5,
};
const line = (person_id: string, given_name: string): Schemas['PersonLine'] => ({
  person_id,
  given_name,
  family_name: 'Moss',
  email: `${person_id}@example.com`,
  phone: null,
  tag_ids: [],
  archived: false,
});
const side = (person_id: string, given_name: string): Schemas['RecordSide'] => ({
  person_id,
  given_name,
  family_name: 'Moss',
  born_on: '1990-03-14',
  archived: person_id === 'per_6',
  contacts: [
    { type: 'email', email: `${person_id}@example.com` },
    { type: 'phone', phone: '+12025550123' },
  ],
  since: '2025-01-05T14:00:00Z',
  signs_in: person_id === 'per_5',
  coming: 1,
  visits: 12,
  passes: 0,
  memberships: 0,
  has_credit: false,
  has_card: false,
});
const [here, twin] = [side('per_5', 'Dee'), side('per_6', 'Deedee')];
const COMPARE = '/api/v1/people/compare?keep_id=';
const answers = {
  ...office,
  '/api/v1/me': {
    ...ana,
    permissions: [{ permission: 'people.view' }, { permission: 'people.edit' }],
  },
  '/api/v1/people/one': dee,
  '/api/v1/people?search=moss&limit=10': { items: [line('per_5', 'Dee'), line('per_6', 'Deedee')] },
  [`${COMPARE}per_5&other_id=per_6`]: {
    keep: here,
    other: twin,
    obstacles: ['works_here', 'same_session'],
    takes_manager: false,
  },
  [`${COMPARE}per_6&other_id=per_5`]: {
    keep: twin,
    other: here,
    obstacles: [],
    takes_manager: false,
  },
  '/api/v1/people/join': {},
  '/api/v1/people/doubles/apart': {},
};

it('joins with the record that someone picks, once nothing stands in the way', async () => {
  const sent = open('/clients/per_5?part=account', answers);
  await press('Join with another record');
  await type('Name, email or phone of the other record', 'moss');
  await press('Search');
  const [itself] = await screen.findAllByRole('button', { name: 'Choose' });
  itself?.click();
  expect(await screen.findByText(/this same record/)).toBeTruthy();
  await type('Name, email or phone of the other record', 'moss');
  await press('Search');
  const [, other] = await screen.findAllByRole('button', { name: 'Choose' });
  other?.click();
  expect(await screen.findByText(/someone who works or worked here/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Join them for good' })).toBeNull();
  await press('Keep the other one instead');
  expect(await screen.findByText(/cannot be undone/)).toBeTruthy();
  await press('Join them for good');
  expect(sent.map(({ input }) => input)).toEqual([{ keep_id: 'per_6', other_id: 'per_5' }]);
});

it('leaves it to a manager when one has something of worth, and says that a card goes', async () => {
  const doubles = {
    ...answers,
    '/api/v1/people/doubles': {
      items: [
        {
          one: line('per_5', 'Dee'),
          two: line('per_6', 'Deedee'),
          alike: 'name',
        },
      ],
    },
    [`${COMPARE}per_5&other_id=per_6`]: {
      keep: here,
      other: { ...twin, has_card: true },
      obstacles: [],
      takes_manager: true,
    },
    // Whoever signs in with the one that goes would find the card of the one that stays.
    [`${COMPARE}per_6&other_id=per_5`]: {
      keep: { ...twin, has_card: true },
      other: here,
      obstacles: [],
      takes_manager: true,
    },
  };
  open('/clients/doubles', doubles);
  await press('Compare Dee Moss and Deedee Moss');
  expect(await screen.findByText(/a manager has to join them/)).toBeTruthy();
  expect(screen.getByText(/record that goes is forgotten/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Join them for good' })).toBeNull();
  await press('Keep the other one instead');
  expect(await screen.findByText(/Every saved card is forgotten/)).toBeTruthy();
  cleanup();
  const permissions = [...answers['/api/v1/me'].permissions, { permission: 'passes.adjust' }];
  const sent = open('/clients/doubles', {
    ...doubles,
    '/api/v1/me': { ...ana, permissions },
  });
  await press('Compare Dee Moss and Deedee Moss');
  await press('Join them for good');
  expect(sent.map(({ input }) => input)).toEqual([{ keep_id: 'per_5', other_id: 'per_6' }]);
});

it('lists records that look alike, to compare or to keep apart', async () => {
  const pair = { one: line('per_5', 'Dee'), two: line('per_6', 'Deedee'), alike: 'address' };
  const sent = open('/clients/doubles', {
    ...answers,
    '/api/v1/people/doubles': [{ items: [pair] }, { items: [] }],
  });
  expect(await screen.findByText('Same email or phone')).toBeTruthy();
  await press('Compare Dee Moss and Deedee Moss');
  expect(await screen.findByText(/same class or session/)).toBeTruthy();
  await press('Cancel');
  await press('Dee Moss and Deedee Moss are different people');
  expect(await screen.findByText('No two records look like the same person.')).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([{ one_id: 'per_5', two_id: 'per_6' }]);
});
