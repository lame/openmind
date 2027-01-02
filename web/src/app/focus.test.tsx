// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../api/client.ts';
import { ana, open, press, refused, type } from '../testing/screen.tsx';

beforeEach(() => {
  document.title = 'Openmind';
});
afterEach(cleanup);

const desk: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'people.view' },
    { permission: 'people.edit' },
    { permission: 'company.edit' },
  ],
};
const answers = {
  '/api/v1/me': desk,
  '/api/v1/people': { items: [], next: null },
  '/api/v1/tags': { items: [] },
};
const focused = () => document.activeElement;
const follow = async (name: string) => {
  const link = await screen.findByRole('link', { name });
  link.focus();
  fireEvent.click(link);
};

it('names the window after the page, and after what it is a part of', async () => {
  open('/clients', answers);
  await waitFor(() => {
    expect(document.title).toBe('Clients · Harbour Yoga');
  });
  await follow('Settings');
  await follow('Business');
  await waitFor(() => {
    expect(document.title).toBe('Business · Settings · Harbour Yoga');
  });
});

it('goes to the title of the next page, and leaves the first one alone', async () => {
  open('/settings', answers);
  const first = await screen.findByRole('heading', { level: 1, name: 'Settings' });
  expect(focused()).toBe(document.body);
  await press('Ana');
  await follow('Your account');
  const second = await screen.findByRole('heading', { level: 1, name: 'Your account' });
  await waitFor(() => {
    expect(focused()).toBe(second);
  });
  expect(first.isConnected).toBe(false);
});

it('goes to the title of each part, and back to the list', async () => {
  open('/settings', answers);
  await follow('Assistants');
  const part = await screen.findByRole('heading', { level: 1, name: 'Assistants' });
  await waitFor(() => {
    expect(focused()).toBe(part);
  });
  const page = within(screen.getByRole('main'));
  fireEvent.click(page.getByRole('link', { name: 'Settings' }));
  const list = await screen.findByRole('heading', { level: 1, name: 'Settings' });
  await waitFor(() => {
    expect(focused()).toBe(list);
  });
});

it('skips the menu', async () => {
  open('/clients', answers);
  const title = await screen.findByRole('heading', { level: 1, name: 'Clients' });
  await follow('Skip to the page');
  expect(focused()).toBe(title);
});

it('closes a dialog while it is still on the page, or the browser could not give the focus back', async () => {
  const close = vi.spyOn(HTMLDialogElement.prototype, 'close');
  const places: boolean[] = [];
  close.mockImplementation(function close(this: HTMLDialogElement) {
    places.push(this.isConnected);
  });
  open('/clients', answers);
  await press('Add a client');
  await screen.findByRole('dialog');
  // React tries each effect twice while it is tested.
  places.length = 0;
  await press('Cancel');
  await waitFor(() => {
    expect(places).toEqual([true]);
  });
  close.mockRestore();
});

it('asks before Escape loses what was typed, and only then', async () => {
  open('/clients', answers);
  await press('Add a client');
  const dialog = await screen.findByRole('dialog');
  await type('First name', 'Dee');
  const field = within(dialog).getByLabelText('First name');
  field.focus();
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  const stay = await screen.findByRole('button', { name: 'Keep typing' });
  expect(focused()).toBe(stay);
  fireEvent.click(stay);
  expect(focused()).toBe(field);
  expect(field).toHaveProperty('value', 'Dee');

  // Who typed on by themselves is asked again.
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  await screen.findByRole('button', { name: 'Keep typing' });
  within(dialog).getByLabelText('Last name').focus();
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Keep typing' })).toBeNull();
  });

  // Twice means it.
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  await screen.findByRole('button', { name: 'Keep typing' });
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

  await press('Add a client');
  fireEvent(await screen.findByRole('dialog'), new Event('cancel', { cancelable: true }));
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
});

it('goes to the field of the next step of a sign-in', async () => {
  open('/sign-in', {});
  await press('Use a password');
  const email = await screen.findByLabelText('Email');
  await waitFor(() => {
    expect(focused()).toBe(email);
  });
});

it('goes to what was around a button that is gone', async () => {
  const session = { created_at: 1, last_seen_at: 1, client: 'web' };
  open('/account', {
    ...answers,
    '/api/v1/auth/sessions': [
      {
        items: [
          { ...session, session_id: 'ses_1', current: true },
          { ...session, session_id: 'ses_2', current: false },
        ],
        sites: [],
      },
      { items: [{ ...session, session_id: 'ses_1', current: true }], sites: [] },
    ],
    '/api/v1/auth/sessions/end': {},
  });
  const end = await screen.findByRole('button', { name: 'Sign out there' });
  const list = end.closest('ul');
  end.focus();
  fireEvent.click(end);
  await waitFor(() => {
    expect(end.isConnected).toBe(false);
  });
  await waitFor(() => {
    expect(focused()).toBe(list);
  });
});

it('goes to the first wrong field, and takes the mark off once it is changed', async () => {
  open('/clients', {
    ...answers,
    '/api/v1/people/create': refused('wrong_fields', [
      { field: 'details.family_name', code: 'too_long' },
      { field: 'details.given_name', code: 'too_long' },
    ]),
  });
  await press('Add a client');
  const dialog = await screen.findByRole('dialog');
  const [first, last] = ['First name', 'Last name'].map((name) =>
    within(dialog).getByLabelText(name),
  );
  for (const field of [first, last]) {
    fireEvent.input(field ?? document.body, { target: { value: 'D' } });
  }
  await press('Save');
  await waitFor(() => {
    expect(focused()).toBe(first);
  });
  expect(within(dialog).getByRole('alert')).toBeTruthy();
  const isWrong = (field: HTMLElement | undefined) => field?.getAttribute('aria-invalid');
  if (first === undefined || last === undefined) {
    throw new Error('no fields');
  }
  fireEvent.input(first, { target: { value: 'Dee' } });
  expect([isWrong(first), isWrong(last)]).toEqual(['false', 'true']);
  expect(within(dialog).getByRole('alert')).toBeTruthy();
  fireEvent.input(last, { target: { value: 'Moss' } });
  expect(within(dialog).queryByRole('alert')).toBeNull();

  await press('Save');
  await waitFor(() => {
    expect(isWrong(first)).toBe('true');
  });
});

it('leaves someone alone who typed on while the answer was on its way', async () => {
  let answer: (response: Response) => void = () => undefined;
  open('/clients', {
    ...answers,
    '/api/v1/people/create': new Promise<Response>((done) => {
      answer = done;
    }),
  });
  await press('Add a client');
  const dialog = await screen.findByRole('dialog');
  await press('Save');
  const email = within(dialog).getByLabelText('Email');
  email.focus();
  answer(refused('wrong_fields', [{ field: 'details.given_name', code: 'missing' }]));
  await waitFor(() => {
    expect(within(dialog).getByLabelText('First name').getAttribute('aria-invalid')).toBe('true');
  });
  expect(focused()).toBe(email);
});

it('goes to what was around a part that is hidden now', async () => {
  open('/clients', answers);
  const search = await screen.findByRole('search');
  const field = within(search).getByRole('searchbox');
  // It has the focus already, as the first thing to do there.
  expect(focused()).toBe(field);
  field.blur();
  field.focus();
  const around = field.parentElement;
  field.hidden = true;
  await waitFor(() => {
    expect(focused()).toBe(around);
  });
});

it('says which fields may not stay empty', async () => {
  open('/sign-in', {});
  await press('Use a password');
  expect(await screen.findByLabelText('Password')).toHaveProperty('required', true);
});
