// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const owner: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'company.edit', studio_id: null }],
};

const company = {
  name: 'Harbour',
  default_language: 'en',
  brand: {},
  version: 1,
  merchants: [{ merchant_id: 'mer_1', name: 'Harbour', state: 'live' }],
};

const people = '/api/v1/exports/rows?export_id=exp_1&merchant_id=mer_1&part=people';

const shows = (more = {}) => {
  const saved: [string, string][] = [];
  const sent = open(
    '/settings/export',
    {
      ...office,
      '/api/v1/me': owner,
      '/api/v1/company': company,
      '/api/v1/marketing/media': { items: [] },
      '/api/v1/exports': {
        items: [{ export_id: 'exp_0', by_name: 'Bo Lee', at: '2027-01-02T15:00:00Z' }],
      },
      '/api/v1/exports/start': { export_id: 'exp_1' },
      ...more,
    },
    { saveText: (text, name) => saved.push([name, text]) },
  );
  return { sent, saved };
};

it('saves a list of several pages as one file', async () => {
  const { saved } = shows({
    [people]: { headers: ['person_id', 'phone'], rows: [['1', '+13055550100']], next: 'here 1' },
    [`${people}&after=here+1`]: { headers: ['person_id', 'phone'], rows: [['2', '']] },
  });
  await screen.findByText(/Bo Lee/);
  await press('Begin');
  await press('Save Clients');
  await screen.findByText('Saved.');
  expect(saved).toEqual([['people.csv', "\uFEFFperson_id,phone\r\n1,'+13055550100\r\n2,\r\n"]]);
});

it('saves an empty list too, so that nobody wonders whether it is missing', async () => {
  const { saved } = shows({ [people]: { headers: ['person_id'], rows: [] } });
  await press('Begin');
  await press('Save Clients');
  await waitFor(() => {
    expect(saved).toEqual([['people.csv', '\uFEFFperson_id\r\n']]);
  });
});

it('saves every table with one row in each line', async () => {
  const at = '/api/v1/exports/tables?export_id=exp_1&with_sensitive=false';
  const { saved } = shows({
    [at]: { lines: ['{"table":"a"}'], next: 'a 1' },
    [`${at}&after=a+1`]: { lines: ['{"table":"b"}'], next: null },
  });
  await press('Begin');
  await press('Save All tables');
  await waitFor(() => {
    expect(saved).toEqual([['openmind-tables.jsonl', '{"table":"a"}\n{"table":"b"}\n']]);
  });
});

it('saves nothing when a page is missing, and says why', async () => {
  const { saved } = shows({
    [people]: { headers: ['person_id'], rows: [['1']], next: 'here 1' },
    [`${people}&after=here+1`]: refused('not_found'),
  });
  await press('Begin');
  await press('Save Clients');
  expect((await screen.findByRole('alert')).textContent).not.toBe('');
  expect(saved).toEqual([]);
});

it('offers the pictures under their names', async () => {
  const address = '/api/v1/marketing/media/file?media_id=med_1';
  shows({
    '/api/v1/marketing/media': { items: [{ media_id: 'med_1', title: 'The room', address }] },
  });
  await press('Begin');
  const heading = await screen.findByRole('heading', { name: 'Pictures and videos' });
  const section = heading.closest('section');
  if (section === null) {
    throw new Error('no section');
  }
  const link = await within(section).findByRole('link', { name: 'The room' });
  expect(link.getAttribute('download')).toBe('The room');
});
