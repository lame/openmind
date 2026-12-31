// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { hub, plan, planned } from '../../testing/harbour-posts.ts';
import type { Platform } from '../../platform/platform.ts';
import { type Answers, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const LINKS = '/api/v1/marketing/links';
const link: Schemas['ShortLinkInfo'] = {
  code: '7k3mx9a',
  link: 'https://studio.example/l/7k3mx9a',
  target: 'https://studio.example/',
  source: 'instagram',
  medium: 'social',
  plan_id: 'pla_1',
  discount_code: null,
  clicks: 1400,
};
const result: Schemas['PlanResult'] = {
  all: { visits: 1500, sign_ups: 3, bookings: 12, sales: 5, new_clients: 2 },
  income: [
    { currency: 'USD', amount: cents(45_000) },
    { currency: 'EUR', amount: cents(1_000) },
  ],
  by_source: [
    {
      source: 'instagram',
      medium: 'social',
      counts: { visits: 1400, sign_ups: 2, bookings: 12, sales: 4, new_clients: 2 },
      income: [{ currency: 'USD', amount: cents(36_000) }],
    },
    {
      source: 'front-door',
      medium: 'other',
      counts: { visits: 100, sign_ups: 1, bookings: 0, sales: 0, new_clients: 0 },
      income: [],
    },
    {
      source: 'code',
      medium: 'code',
      counts: { visits: 0, sign_ups: 0, bookings: 0, sales: 1, new_clients: 0 },
      income: [{ currency: 'USD', amount: cents(9_000) }],
    },
  ],
};

const twins = [link, { ...link, code: 'aa2bb3c', target: 'https://studio.example/account' }];

const show = (
  answers: Answers = {},
  copy: Platform['copy'] = () => Promise.resolve(true),
  more: Partial<Platform> = {},
) =>
  open(
    '/marketing/plans/pla_1',
    {
      ...hub([]),
      [LINKS]: { items: [link, { ...link, code: 'other', plan_id: null, source: 'email' }] },
      '/api/v1/marketing/plans/result': result,
      '/api/v1/marketing/posts?plan_id=pla_1': { items: [{ ...planned, plan_id: 'pla_1' }] },
      ...answers,
    },
    { copy, ...more },
  );

it('shows what a plan brought in beside its goal, and where it came from', async () => {
  show();
  const bar = await screen.findByRole('progressbar', { name: '12 of 40 · Bookings' });
  expect(bar.getAttribute('value')).toBe('12');
  const cells = (name: string) => {
    const row = screen.getByRole('rowheader', { name }).closest('tr');
    return within(row ?? document.body)
      .getAllByRole('cell')
      .map(({ textContent }) => textContent);
  };
  expect(cells('Instagram')).toEqual(['1,400', '2', '12', '4', '2', '$360.00']);
  expect(cells('front-door')).toEqual(['100', '1', '0', '0', '0', '0']);
  expect(cells('With a code, without a link')).toEqual(['0', '0', '0', '1', '0', '$90.00']);
  expect(cells('Together')).toEqual(['1,500', '3', '12', '5', '2', '$450.00 + €10.00']);
});

it('is reached from the list of plans, and says when there is nothing to count', async () => {
  open('/marketing/plans', {
    ...hub([]),
    [LINKS]: { items: [] },
    '/api/v1/marketing/plans': { items: [{ ...plan, goal: null }] },
    '/api/v1/marketing/plans/result': {
      all: { visits: 0, sign_ups: 0, bookings: 0, sales: 0, new_clients: 0 },
      income: [],
      by_source: [],
    },
    '/api/v1/marketing/posts?plan_id=pla_1': { items: [] },
  });
  (await screen.findByRole('link', { name: 'January launch' })).click();
  expect(await screen.findByText(/^Nothing to count yet/)).toBeTruthy();
  expect(await screen.findByText('There are no links yet.')).toBeTruthy();
  expect(screen.queryByRole('progressbar')).toBeNull();
});

it('says when the plan is no longer there', async () => {
  show({ '/api/v1/marketing/plans': { items: [] } });
  expect(await screen.findByText('A plan that was removed')).toBeTruthy();
});

it('makes a link for a place it knows, and for one that someone names', async () => {
  const sent = show({ [`${LINKS}/create`]: link });
  await press('Make a link');
  await type('Where it stands', 'poster');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      source: 'poster',
      medium: 'print',
      target: 'https://studio.example/',
      plan_id: 'pla_1',
      discount_id: null,
    });
  });
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  await press('Make a link');
  await type('Where it stands', 'other');
  await type('What to call that place', 'Café de la Esquina!');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ source: 'cafe-de-la-esquina', medium: 'other' });
  });
});

it('marks a place without a name', async () => {
  const wrong = refused('wrong_fields', [{ field: 'source', code: 'wrong_form' }]);
  show({ [`${LINKS}/create`]: wrong });
  await press('Make a link');
  await type('Where it stands', 'other');
  await press('Save');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
});

it('copies a link, shows its code, and leads it elsewhere', async () => {
  const copied: string[] = [];
  const copy = (text = '') => {
    copied.push(text);
    return Promise.resolve(true);
  };
  const sent = show({ [`${LINKS}/change`]: {} }, copy);
  await press('Copy the link: Instagram');
  expect(await screen.findByText('Copied.')).toBeTruthy();
  expect(copied).toEqual([link.link]);
  expect(screen.queryByRole('button', { name: 'Copy the link: Email' })).toBeNull();
  await press('QR code: Instagram');
  expect(await screen.findByRole('img', { name: `QR code for ${link.link}` })).toBeTruthy();
  await press('Back');
  await press('Lead it elsewhere: Instagram');
  await type('The page it leads to', 'https://studio.example/?day=2027-02-01');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      code: '7k3mx9a',
      target: 'https://studio.example/?day=2027-02-01',
    });
  });
});

it('saves the code as a picture, or says that it could not', async () => {
  const saved: [number, string][] = [];
  const saveCode: Platform['saveCode'] = (rows, name) => {
    saved.push([rows.length, name]);
    return Promise.resolve(saved.length > 1);
  };
  show({}, undefined, { saveCode });
  await press('QR code: Instagram');
  await press('Download the picture');
  expect(await screen.findByText(/^This browser can not make the picture/)).toBeTruthy();
  await press('Download the picture');
  await waitFor(() => {
    expect(screen.queryByRole('alert')).toBeNull();
  });
  expect(saved.map(([, name]) => name)).toEqual(['qr-7k3mx9a.png', 'qr-7k3mx9a.png']);
  // Four white dots on each side of the smallest codes, which have 21 dots and more.
  expect(saved[0]?.[0]).toBeGreaterThanOrEqual(29);
});

it('shows the posts of the plan with their state, and opens one', async () => {
  show();
  expect(await screen.findByText(/Instagram · harbouryoga · Planned/)).toBeTruthy();
  await press('Come to the bay');
  expect(await screen.findByRole('button', { name: 'Move it' })).toBeTruthy();
});

it('tells two links at the same place apart', async () => {
  show({ [LINKS]: { items: twins } });
  expect(await screen.findByRole('button', { name: 'QR code: Instagram (aa2bb3c)' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'QR code: Instagram (7k3mx9a)' })).toBeTruthy();
});

it('says so when the posts can not be shown', async () => {
  show({ '/api/v1/marketing/calendar': refused('unavailable') });
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy();
});
