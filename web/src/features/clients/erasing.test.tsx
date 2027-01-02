// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const owner: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'people.view', studio_id: null },
    { permission: 'people.edit', studio_id: null },
    { permission: 'company.edit', studio_id: null },
  ],
};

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

const answers = {
  ...office,
  '/api/v1/me': owner,
  '/api/v1/people/one': dee,
  '/api/v1/people': { items: [], next: null },
  '/api/v1/people/notes': { items: [], some_hidden: false },
  '/api/v1/tags': { items: [] },
  '/api/v1/client-levels': { items: [] },
};

const look = { unsettled: [], mentions: [] };

it('shows what has to be settled first, and no form', async () => {
  open('/clients/per_5?part=account', {
    ...answers,
    '/api/v1/people/erasure': { unsettled: ['membership'], mentions: [] },
  });
  await press("Delete this client's data");
  expect(await screen.findByText(/End it first/)).toBeTruthy();
  expect(screen.queryByLabelText('Type Dee Moss to confirm')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Delete for good' })).toBeNull();
});

it('sends the typed name and leaves the page', async () => {
  const sent = open('/clients/per_5?part=account', {
    ...answers,
    '/api/v1/people/erasure': look,
    '/api/v1/people/erase': {},
  });
  await press("Delete this client's data");
  await type('Type Dee Moss to confirm', 'Dee Moss');
  await press('Delete for good');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: "Delete this client's data" })).toBeNull();
  });
  expect(sent.map(({ input }) => input)).toContainEqual({
    person_id: 'per_5',
    typed_name: 'Dee Moss',
  });
});

it('says at the field when the name is not right', async () => {
  open('/clients/per_5?part=account', {
    ...answers,
    '/api/v1/people/erasure': look,
    '/api/v1/people/erase': refused('wrong_fields', [{ field: 'typed_name', code: 'wrong_form' }]),
  });
  await press("Delete this client's data");
  await type('Type Dee Moss to confirm', 'Dee');
  await press('Delete for good');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(screen.getByLabelText('Type Dee Moss to confirm')).toBeTruthy();
});

it('shows where the name still stands, without blocking', async () => {
  open('/clients/per_5?part=account', {
    ...answers,
    '/api/v1/people/erasure': {
      unsettled: [],
      mentions: [
        { in: 'task', about: 'Call Dee about the class' },
        { in: 'note', about: 'Dee asked for a later time' },
      ],
    },
  });
  await press("Delete this client's data");
  expect(await screen.findByText(/Their name also stands here/)).toBeTruthy();
  expect(screen.getByText(/Call Dee about the class/)).toBeTruthy();
  expect(screen.getByText(/Note about someone else/)).toBeTruthy();
  expect(screen.getByLabelText('Type Dee Moss to confirm')).toBeTruthy();
});

it('shows no section without company.edit', async () => {
  open('/clients/per_5?part=account', {
    ...answers,
    '/api/v1/me': {
      ...owner,
      permissions: [
        { permission: 'people.view', studio_id: null },
        { permission: 'people.edit', studio_id: null },
      ],
    },
  });
  expect(await screen.findByRole('heading', { name: 'Dee Moss' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: "Delete this client's data" })).toBeNull();
});
