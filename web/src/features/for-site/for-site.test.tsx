// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const asked = {
  site_id: 'sit_1',
  return_to: 'https://www.example.com/book?class=7',
  state: '123',
  code_challenge: 'a-challenge',
  code_challenge_method: 'S256',
};
const address = `/sign-in/for-site?${new URLSearchParams(asked).toString()}`;
const back = 'https://www.example.com/book?class=7&grant_code=1&state=123';
const answers = {
  '/api/v1/me': ana,
  '/api/v1/sites/session/asked': { name: 'Our website', host: 'www.example.com' },
  '/api/v1/sites/session/allow': { address: back },
};
/** Opens the page, and notes where the person is sent. */
function visit(more: Record<string, unknown> = {}) {
  const left: string[] = [];
  const leave = (to: string) => void left.push(to);
  const sent = open(address, { ...answers, ...more }, { leave });
  return { left, sent };
}

it('names the website, and sends a person back only once they say so', async () => {
  const { left, sent } = visit();
  expect(await screen.findByRole('heading', { name: 'Sign in to www.example.com' })).toBeTruthy();
  expect(screen.getByText(/You are signed in as Ana/)).toBeTruthy();
  expect([left, sent]).toEqual([[], []]);
  await press('Go on to www.example.com');
  expect(await screen.findByText(/on your way back/)).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ asked });
  expect(left).toEqual([back]);
});

it('sends nobody to a website that the studio has not listed', async () => {
  const { left } = visit({ '/api/v1/sites/session/asked': refused('origin_not_listed') });
  expect(await screen.findByText(/has not added this website/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Go on/ })).toBeNull();
  expect(left).toEqual([]);
});

it('lets a visitor sign in first, and someone new say their name', async () => {
  visit({ '/api/v1/me': refused('needs_sign_in') });
  expect(await screen.findByText(/go back to the website/)).toBeTruthy();
  cleanup();
  visit({ '/api/v1/me': { ...ana, given_name: '' } });
  expect(await screen.findByLabelText(/First name|Given name/)).toBeTruthy();
});
