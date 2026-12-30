// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const site: Schemas['SiteInfo'] = {
  site_id: 'sit_1',
  studio_id: null,
  name: 'Our website',
  origins: [{ origin: 'https://www.example.com', keeps_sign_in: false }],
  returns: [],
  allows: { sign_in: true, payment: true },
  keys: [
    { site_key_id: 'sik_1', name: 'Old server', ends_at: '2027-06-01T12:00:00Z', ends_soon: true },
  ],
  build: null,
  version: 3,
};
const studios = [
  { studio_id: 'stu_1', name: 'Harbour' },
  { studio_id: 'stu_2', name: 'Hill' },
];
const CREATE = '/api/v1/sites/create';
const office = {
  '/api/v1/me': { ...ana, permissions: [{ permission: 'company.edit', studio_id: null }] },
  '/api/v1/studios': { items: studios },
  '/api/v1/sites': { items: [] },
  '/api/v1/webhooks': { items: [] },
  [CREATE]: { site_id: 'sit_1' },
};
const LINK = '/settings/websites?name=New%20site&origin=https%3A%2F%2Fwww.example.com&sign_in=1';

it('adds a website with its addresses', async () => {
  const sent = open('/settings/websites', office);
  expect(await screen.findByText('No website stands here yet.')).toBeTruthy();
  await press('Add a website');
  await type('Name', 'Our website');
  await type('Addresses of the website', 'https://www.example.com/\nhttps://example.com');
  fireEvent.change(await screen.findByLabelText('For which studio'), {
    target: { value: 'stu_2' },
  });
  fireEvent.submit((await screen.findByRole('dialog')).querySelector('form') ?? document.body);
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({
      path: CREATE,
      input: {
        studio_id: 'stu_2',
        name: 'Our website',
        origins: ['https://www.example.com', 'https://example.com'],
        returns: [],
        allows: { sign_in: true, payment: true },
      },
    });
  });
});

it('fills in what a link asks for, and adds nothing by itself', async () => {
  const sent = open(LINK, office);
  expect(await screen.findByText(/Nothing has been added yet/)).toBeTruthy();
  expect(sent).toEqual([]);
  expect((await screen.findByLabelText<HTMLInputElement>('Name')).value).toBe('New site');
  const [add] = await screen.findAllByRole('button', { name: 'Add a website' });
  fireEvent.submit(add?.closest('form') ?? document.body);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({
      studio_id: null,
      origins: ['https://www.example.com'],
      allows: { sign_in: true, payment: false },
    });
  });
  await waitFor(() => {
    expect(screen.queryByText(/Nothing has been added yet/)).toBeNull();
  });
});

it('shows every address of a link, and waits until it knows the studios', async () => {
  const two = `${LINK}&origin=https%3A%2F%2Fshop.example.com&payment=false`;
  open(two, { ...office, '/api/v1/studios': refused('unavailable') });
  await screen.findByText(/Nothing has been added yet/);
  const shown = screen.getAllByRole('listitem').map((one) => one.textContent);
  expect(shown).toEqual(['https://www.example.com', 'https://shop.example.com']);
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy();
  expect(screen.queryByLabelText('Visitors can buy there')).toBeNull();
  cleanup();
  open(two, office);
  const pays = await screen.findByLabelText<HTMLInputElement>('Visitors can buy there');
  expect(pays.checked).toBe(false);
});

it('says so when what a link asks for is there already, or not wanted', async () => {
  open(LINK, { ...office, '/api/v1/sites': { items: [site] } });
  expect(await screen.findByText(/stands here already, under "Our website"/)).toBeTruthy();
  cleanup();
  const sent = open(LINK, office);
  await press('Do not add it');
  await waitFor(() => {
    expect(screen.queryByText(/Someone asks you/)).toBeNull();
  });
  expect(sent).toEqual([]);
});

it('says what visitors may do, changes it and removes it', async () => {
  const sent = open('/settings/websites', {
    ...office,
    '/api/v1/sites': { items: [site] },
    '/api/v1/sites/change': {},
    '/api/v1/sites/remove': {},
  });
  expect(await screen.findByText(/Sign in and book · Buy · Visitors sign in again/)).toBeTruthy();
  await press('Change Our website');
  fireEvent.click(await screen.findByLabelText('Visitors can buy there'));
  fireEvent.submit((await screen.findByRole('dialog')).querySelector('form') ?? document.body);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      site_id: 'sit_1',
      version: 3,
      name: 'Our website',
      origins: ['https://www.example.com'],
      returns: [],
      allows: { sign_in: true, payment: false },
    });
  });
  await press('Remove Our website');
  fireEvent.submit((await screen.findByRole('dialog')).querySelector('form') ?? document.body);
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({
      path: '/api/v1/sites/remove',
      input: { site_id: 'sit_1' },
    });
  });
});

it('makes a key for the server of a website, shows it once, and ends one', async () => {
  const MAKE = '/api/v1/sites/keys/create';
  const END = '/api/v1/sites/keys/end';
  const sent = open('/settings/websites', {
    ...office,
    '/api/v1/sites': { items: [site] },
    [MAKE]: { site_key_id: 'sik_2', key: 'osk.made', ends_at: '2028-01-05T12:00:00Z' },
    [END]: {},
  });
  await press('Keys for the server of Our website');
  expect(await screen.findByText(/until June 1, 2027/)).toBeTruthy();
  expect(screen.getByText(/^Make a new key and give it/)).toBeTruthy();
  await type('Where it is used', 'New server');
  await press('Make a key for a year');
  expect(await screen.findByText('osk.made')).toBeTruthy();
  expect(sent.at(-1)).toMatchObject({
    path: MAKE,
    input: { site_id: 'sit_1', name: 'New server', days: 365 },
  });
  await press('End the key "Old server"');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: END, input: { site_key_id: 'sik_1' } });
  });
});

it('starts the build of a website, says how it went, and stops it', async () => {
  const SET = '/api/v1/sites/build/set';
  const build = { host: 'api.example.com', state: 'failed', at: '2027-01-05T14:00:00Z' };
  const sent = open('/settings/websites', {
    ...office,
    '/api/v1/sites': { items: [{ ...site, build }] },
    [SET]: {},
  });
  expect(await screen.findByText(/api.example.com did not start the build/)).toBeTruthy();
  await press('Start the build of Our website');
  const hook = 'https://api.example.com/hooks/1';
  await type('Address that starts the build', hook);
  fireEvent.submit((await screen.findByRole('dialog')).querySelector('form') ?? document.body);
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: SET, input: { site_id: 'sit_1', address: hook } });
  });
  await press('Start the build of Our website');
  await press('No longer start the build of Our website');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({ path: SET, input: { site_id: 'sit_1', address: null } });
  });
});

it('offers no sixth key', async () => {
  const keys = Array.from({ length: 5 }, (_, number) => ({
    site_key_id: `sik_${String(number)}`,
    name: `Server ${String(number)}`,
    ends_at: '2028-01-05T12:00:00Z',
    ends_soon: false,
  }));
  open('/settings/websites', { ...office, '/api/v1/sites': { items: [{ ...site, keys }] } });
  await press('Keys for the server of Our website');
  expect(await screen.findByText('End a key to make another one.')).toBeTruthy();
  expect(screen.queryByLabelText('Where it is used')).toBeNull();
});
