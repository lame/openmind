// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { harbour, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const sleep: Schemas['WebinarShown'] = {
  live_event_id: 'liv_1',
  studio_id: 'stu_1',
  copy: { en: { title: 'Sleep', description: 'An hour with questions.', handout: null } },
  language: 'es',
  starts_at: '2027-01-29T00:30:00Z',
  ends_at: '2027-01-29T01:30:00Z',
  time_zone: 'America/New_York',
  is_full: false,
  gift: { product_id: 'prd_1', stays_for: 30, needs_news: true, only_new: true },
  gift_name: { en: 'One class' },
};
const answers = {
  '/api/instance': { ...harbour, features: ['webinars'] },
  '/api/v1/webinars': {
    items: [
      sleep,
      {
        ...sleep,
        live_event_id: 'liv_2',
        copy: { en: { title: 'Feet' } },
        is_full: true,
        gift: null,
      },
    ],
  },
  '/api/v1/webinars/sign-up': { state: 'in' },
};

it('signs a visitor up, with a yes to news only where they gave it', async () => {
  const sent = open('/webinars', answers, { timeZone: 'America/Los_Angeles' });
  expect(await screen.findByRole('link', { name: 'Webinars' })).toBeTruthy();
  const said = await screen.findAllByText(/Thursday, January 28, 2027, 7:30/);
  expect(said[0]?.textContent).toContain('4:30');
  expect(screen.getByText(/Stay 30 minutes and you can get: One class/)).toBeTruthy();
  expect(screen.getAllByText('In Spanish')).toHaveLength(2);
  expect(screen.getByText('Full')).toBeTruthy();
  await press('Sign up: Sleep');
  await pressLast('Sign up');
  expect(await screen.findAllByText('This is missing.')).toHaveLength(2);
  await type('First name', 'Flo');
  await type('Email', 'flo@example.com');
  const news = 'Send me news and offers by email. I can stop them at any time.';
  expect(screen.getByLabelText<HTMLInputElement>(news).checked).toBe(false);
  fireEvent.click(screen.getByLabelText(news));
  await pressLast('Sign up');
  expect(await screen.findByText(/Your link is on its way by email/)).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([
    {
      live_event_id: 'liv_1',
      given_name: 'Flo',
      family_name: '',
      email: 'flo@example.com',
      language: 'en',
      news_words: news,
    },
  ]);
});

it('says when none is planned', async () => {
  open('/webinars', { ...answers, '/api/v1/webinars': { items: [] } });
  expect(await screen.findByText('No webinar is planned right now.')).toBeTruthy();
});
