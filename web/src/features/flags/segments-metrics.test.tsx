// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { flagHub, members } from '../../testing/harbour-flags.ts';
import { open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const SEGMENTS = '/api/v1/flags/segments';
const METRICS = '/api/v1/flags/metrics';
const gold: Schemas['FlagSegmentInfo'] = {
  key: 'gold-members',
  name: 'Gold members',
  description: '',
  rules: [{ all: members.all, share_bps: null, by: { kind: 'visitor', attribute: null } }],
  included: 2,
  excluded: 0,
  used_by: [],
  version: 5,
};
const showSegments = (answers = {}) =>
  open('/marketing/segments', { ...flagHub([]), [SEGMENTS]: { items: [gold] }, ...answers });

it('adds a rule to a segment and keeps the ones it has', async () => {
  const sent = showSegments({ [`${SEGMENTS}/save`]: {} });
  expect(await screen.findByText('gold-members · 2 named as in it · not used')).toBeTruthy();
  await press('Add a rule: Gold members');
  await type('What is asked', 'country');
  await type('Values', 'es');
  await type('Only this part of them, in percent', '25');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      key: 'gold-members',
      name: 'Gold members',
      description: '',
      rules: [
        ...gold.rules,
        {
          all: [
            { kind: 'visitor', attribute: 'country', is: 'one_of', values: ['es'], not: false },
          ],
          share_bps: 2500,
          by: { kind: 'visitor', attribute: null },
        },
      ],
      version: 5,
    });
  });
});

it('takes a rule out of a segment', async () => {
  const sent = showSegments({ [`${SEGMENTS}/save`]: {} });
  await press('Rule 1: Gold members');
  await pressLast('Remove');
  expect(await screen.findByText(/^Whoever fits only this rule/)).toBeTruthy();
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ rules: [], version: 5 });
  });
});

it('names who is in a segment, and shows who already is', async () => {
  const sent = showSegments({
    [`${SEGMENTS}/named`]: {
      items: [{ kind: 'visitor', key: 'v1', is_in: true, until: null }],
      next: null,
    },
    [`${SEGMENTS}/name`]: {},
  });
  await press('Named visitors: Gold members');
  expect(await screen.findByText('visitor v1: in it')).toBeTruthy();
  await type('Whom', 'v2\n\n v3 ');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      segment: 'gold-members',
      kind: 'visitor',
      keys: ['v2', 'v3'],
      place: 'included',
      until: null,
    });
  });
});

it('makes a metric of an amount', async () => {
  const sent = open('/marketing/metrics', { ...flagHub([]), [`${METRICS}/create`]: {} });
  await press('Make a metric');
  await type('Key', 'spent');
  await type('Name', 'Spent');
  await type('What is counted', 'amount');
  await type('Event', 'order-paid');
  fireEvent.click(await screen.findByLabelText('Whoever does nothing counts as 0'));
  await type('What is better', 'less');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      key: 'spent',
      name: 'Spent',
      description: '',
      measure: {
        counting: {
          type: 'amount',
          event: 'order-paid',
          of: 'total',
          nothing_is_zero: false,
          percentile: null,
        },
        more_is_better: false,
        hours: 168,
      },
    });
  });
});

it('puts a metric of several steps in words', async () => {
  const measure = {
    counting: { type: 'steps', events: ['class-seen', 'class-booked'] },
    more_is_better: true,
    hours: 1,
  };
  const metric = { key: 'path', name: 'Path', description: '', is_archived: false, version: 1 };
  open('/marketing/metrics', { ...flagHub([]), [METRICS]: { items: [{ ...metric, measure }] } });
  expect(
    await screen.findByText(/class-seen, then class-booked · More is better · within 1 hour$/),
  ).toBeTruthy();
});

it('does not take a part of more than everyone, nor a rule without a question', async () => {
  const sent = showSegments({ [`${SEGMENTS}/save`]: {} });
  const link = await screen.findByRole('link', { name: 'Flags' });
  expect(link.getAttribute('aria-current')).toBe('page');
  await press('Add a rule: Gold members');
  await screen.findByRole('group', { name: 'Question 1' });
  expect(screen.queryByRole('button', { name: 'Remove: Question 1' })).toBeNull();
  await press('Add a question');
  await press('Remove: Question 2');
  expect(document.activeElement?.contains(screen.getByRole('group', { name: 'Question 1' }))).toBe(
    true,
  );
  expect(document.activeElement).not.toBe(document.body);
  const before = sent.length;
  await type('Only this part of them, in percent', '150');
  await press('Save');
  const share = screen.getByLabelText('Only this part of them, in percent');
  await waitFor(() => {
    expect(share.getAttribute('aria-invalid')).toBe('true');
  });
  expect(sent).toHaveLength(before);
});
