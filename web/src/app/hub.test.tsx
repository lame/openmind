// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { flagHub, heading as flag } from '../testing/harbour-flags.ts';
import { open } from '../testing/screen.tsx';

afterEach(cleanup);

const onPage = () => within(screen.getByRole('main'));

it('lists the parts of marketing in their groups, each with what it is for', async () => {
  open('/marketing', flagHub([]));
  const group = within(await screen.findByRole('region', { name: 'Try out' }));
  expect(group.getAllByRole('link').map((one) => one.textContent)).toEqual([
    'A/B tests',
    'Flags',
    'Segments',
    'Metrics',
  ]);
  expect(group.getByText('What a test counts')).toBeTruthy();
});

it('leads to what belongs together, and back', async () => {
  open('/marketing/segments', flagHub([]));
  await screen.findByRole('heading', { level: 1, name: 'Segments' });
  const beside = within(await screen.findByRole('navigation', { name: 'More under "Try out"' }));
  expect(beside.getByRole('link', { name: 'Segments' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(beside.getByRole('link', { name: 'Metrics' }));
  await screen.findByRole('heading', { level: 1, name: 'Metrics' });
  fireEvent.click(onPage().getByRole('link', { name: 'Marketing' }));
  expect(await screen.findByRole('region', { name: 'Plan' })).toBeTruthy();
});

it('leads back from one flag to all flags, also when there is no such flag', async () => {
  open('/marketing/flags/gone', flagHub([]));
  await screen.findByRole('heading', { level: 1, name: 'Flags' });
  const back = onPage().getByRole('link', { name: 'Flags' });
  expect(back.getAttribute('href')).toBe('/marketing/flags');
  expect(back.getAttribute('aria-current')).toBeNull();
});

it('goes to the name of the flag that one opens, and names the window after it', async () => {
  open('/marketing/flags', flagHub([flag]));
  fireEvent.click(await screen.findByRole('link', { name: flag.name }));
  const title = await screen.findByRole('heading', { level: 1, name: flag.name });
  await waitFor(() => {
    expect(document.activeElement).toBe(title);
  });
  expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1);
  expect(document.title).toBe(`${flag.name} · Flags · Marketing · Harbour Yoga`);
});

it('says so where someone may change nothing', async () => {
  open('/settings', flagHub([]));
  expect(await screen.findByText('There is nothing here that you may change.')).toBeTruthy();
});
