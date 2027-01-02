// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { ana, open, press } from '../testing/screen.tsx';

afterEach(cleanup);

const held = { ...ana, needs_second_factor: true, second_ways: ['authenticator' as const] };
const client = { ...ana, needs_second_factor: false };
const second = { challenge_id: 'cha_2', ways: ['authenticator' as const] };
const line = /You work here\. One more step opens the staff side\./;
const staffSideWords = /You work here, so one more step opens the staff side\./;

const toOf = (link: HTMLElement): string | null =>
  new URL(link.getAttribute('href') ?? '', 'https://studio.example').searchParams.get('to');

it('leads from the start to the staff side once, and stays after Later', async () => {
  open('/', { '/api/v1/me': held, '/api/v1/auth/second-step/start': second });
  expect(await screen.findByText(staffSideWords)).toBeTruthy();
  await press('Later');
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(await screen.findByText(line)).toBeTruthy();
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/');
});

it('leads from a staff page to the staff side once, and stays after Later', async () => {
  open('/today', { '/api/v1/me': held, '/api/v1/auth/second-step/start': second });
  expect(await screen.findByText(staffSideWords)).toBeTruthy();
  await press('Later');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
  expect(await screen.findByText(line)).toBeTruthy();
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/today');
});

it('stays after Later on a page that is loaded anew, and is not led around for ever', async () => {
  const leave = vi.fn();
  const answers = { '/api/v1/me': held, '/api/v1/auth/second-step/start': second };
  open('/videos/manage', answers, { leave });
  expect(await screen.findByText(staffSideWords)).toBeTruthy();
  await press('Later');
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/videos/manage');
  expect(leave).not.toHaveBeenCalled();
});

it('does not leave the account, but shows the line there', async () => {
  open('/account', { '/api/v1/me': held });
  expect(await screen.findByRole('heading', { name: 'Your account' })).toBeTruthy();
  expect(await screen.findByText(line)).toBeTruthy();
  expect(screen.queryByText(staffSideWords)).toBeNull();
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/account');
});

it('does not leave a paying page, but shows the line there', async () => {
  open('/pay/ord_1', { '/api/v1/me': held });
  expect(await screen.findByRole('heading', { name: 'Pay' })).toBeTruthy();
  expect(await screen.findByText(line)).toBeTruthy();
  expect(screen.queryByText(staffSideWords)).toBeNull();
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/pay/ord_1');
});

it('does not leave the prices, but shows the line there', async () => {
  open('/prices', { '/api/v1/me': held });
  expect(await screen.findByRole('heading', { name: 'Prices' })).toBeTruthy();
  expect(await screen.findByText(line)).toBeTruthy();
  expect(screen.queryByText(staffSideWords)).toBeNull();
  const link = await screen.findByRole('link', { name: 'Open the staff side' });
  expect(toOf(link)).toBe('/prices');
});

it('shows neither the lead nor the line to a client', async () => {
  open('/', { '/api/v1/me': client });
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
  expect(screen.queryByText(line)).toBeNull();
  expect(screen.queryByText(staffSideWords)).toBeNull();
  expect(screen.queryByRole('link', { name: 'Open the staff side' })).toBeNull();
});
