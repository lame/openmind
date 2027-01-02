// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager, office, tuesday } from '../../testing/harbour-week.ts';
import { alertText, ana, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const LIST = '/api/v1/substitutes';
const bo = { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee' };
const cy = { person_id: 'per_3', given_name: 'Cy', family_name: 'Fox' };
const me = { person_id: ana.person_id, given_name: 'Ana', family_name: 'Diaz' };

const wanted: Schemas['SubstitutionInfo'] = {
  substitution_id: 'sub_1',
  session_id: 'ses_1',
  service_id: 'svc_1',
  when: tuesday.when,
  instructor: bo,
  note: '',
  state: 'open',
  taken_by: null,
  free: [],
  said_no: [],
  can_answer: true,
  can_decide: false,
  can_stop: false,
  version: 3,
};

const saidSoFar = async (text: string) => {
  await waitFor(() => {
    expect(screen.getAllByRole('status').map((one) => one.textContent)).toContain(text);
  });
};

it('takes a class of someone else, and says that it is theirs', async () => {
  const lists = [{ items: [{ ...wanted, note: 'Bring the blocks' }] }, { items: [] }];
  const sent = open('/substitutes', {
    ...office,
    [LIST]: lists,
    '/api/v1/substitutes/answer': { state: 'found' },
  });
  expect(await screen.findByText('Instead of Bo Lee · Nobody has said yes yet')).toBeTruthy();
  expect(screen.getByText('Note: Bring the blocks')).toBeTruthy();
  await press('I can give it: Slow Flow, Tuesday, January 5, 9:30 AM');
  await saidSoFar('This class is yours now. Thank you!');
  expect(await screen.findByText('No class needs a substitute.')).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({
    studio_id: 'stu_1',
    substitution_id: 'sub_1',
    yes: true,
    version: 3,
  });
});

it('says when someone else was faster', async () => {
  open('/substitutes', {
    ...office,
    [LIST]: { items: [wanted] },
    '/api/v1/substitutes/answer': refused('someone_said_yes'),
  });
  await press('I can give it: Slow Flow, Tuesday, January 5, 9:30 AM');
  expect(await alertText()).toContain('Someone else has said yes already.');
});

it('lets whoever said yes take it back while it waits', async () => {
  const waiting = { ...wanted, state: 'waiting', taken_by: me };
  const sent = open('/substitutes', {
    ...office,
    [LIST]: { items: [waiting] },
    '/api/v1/substitutes/answer': { state: 'open' },
  });
  await press('Take back my yes: Slow Flow, Tuesday, January 5, 9:30 AM');
  await saidSoFar('Thank you for the answer.');
  expect(screen.queryByText('I can give it')).toBeNull();
  expect(sent.at(-1)?.input).toMatchObject({ yes: false });
});

it('shows a manager who can and who cannot, and lets them decide', async () => {
  const runs = { ...wanted, can_answer: false, can_stop: true };
  const waiting = {
    ...runs,
    substitution_id: 'sub_2',
    state: 'waiting',
    taken_by: cy,
    can_decide: true,
  };
  const sent = open('/substitutes', {
    ...office,
    [LIST]: { items: [{ ...runs, free: [cy], said_no: [me] }, waiting] },
    '/api/v1/substitutes/decide': {},
    '/api/v1/substitutes/stop': {},
  });
  expect(await screen.findByText('Can still say yes: Cy Fox')).toBeTruthy();
  expect(screen.getByText('Not possible: Ana Diaz')).toBeTruthy();
  await press('Give it to Cy Fox: Slow Flow, Tuesday, January 5, 9:30 AM');
  await saidSoFar('They give the class now, and the schedule shows it.');
  await press('Look for someone else: Slow Flow, Tuesday, January 5, 9:30 AM');
  await saidSoFar('The search goes on without them.');
  await pressLast('Stop looking: Slow Flow, Tuesday, January 5, 9:30 AM');
  await saidSoFar('Nobody is asked any more. The class stays with whoever had it.');
  expect(sent.map(({ input }) => input)).toMatchObject([
    { substitution_id: 'sub_2', accept: true, version: 3 },
    { substitution_id: 'sub_2', accept: false },
    { substitution_id: 'sub_2' },
  ]);
});

const pressCard = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
};

const instructor = (person_id: string) => ({
  ...ana,
  person_id,
  permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }],
});

it('asks for a substitute from the schedule, for a class of one’s own', async () => {
  const sent = open('/calendar', {
    ...office,
    '/api/v1/me': instructor('per_2'),
    '/api/v1/substitutes/ask': { substitution_id: 'sub_1', asked: 2 },
  });
  await pressCard();
  await press('Find a substitute');
  await type('Note', 'Bring the blocks');
  await press('Ask everyone who can');
  await saidSoFar('2 people can give it and are asked.');
  expect(screen.getByRole('link', { name: 'See who can' }).getAttribute('href')).toBe(
    '/substitutes?studio=stu_1',
  );
  expect(sent.at(-1)?.input).toEqual({
    studio_id: 'stu_1',
    session_id: 'ses_1',
    note: 'Bring the blocks',
  });
});

it('does not offer it for a class of someone else, or twice', async () => {
  open('/calendar', { ...office, '/api/v1/me': instructor('per_9') });
  await pressCard();
  await screen.findByRole('button', { name: 'Close' });
  expect(screen.queryByRole('button', { name: 'Find a substitute' })).toBeNull();
  cleanup();
  open('/calendar', { ...office, [LIST]: { items: [wanted] } });
  await pressCard();
  expect(await screen.findByText(/A substitute is being looked for/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Find a substitute' })).toBeNull();
});

it('sets the rules of a studio, and who can give what', async () => {
  const sent = open('/settings/rules', {
    ...office,
    '/api/v1/me': manager,
    '/api/v1/studios/substitute-rules': {
      rules: { needs_approval: false, warn_hours: 24 },
      version: 3,
    },
    '/api/v1/studios/substitute-rules/set': {},
    '/api/v1/services/teachers': { items: [{ service_id: 'svc_1', person_ids: ['per_2'] }] },
    '/api/v1/services/teachers/set': {},
  });
  await press('Change: Substitutes, Bay');
  await type('When someone says yes', 'yes');
  await type('Tell managers when nobody has said yes, hours before the class', '48');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      studio_id: 'stu_1',
      version: 3,
      rules: { needs_approval: true, warn_hours: 48 },
    });
  });
  fireEvent.click(within(screen.getByRole('main')).getByRole('link', { name: 'Settings' }));
  fireEvent.click(await screen.findByRole('link', { name: 'What you offer' }));
  await press('Who can give it: Slow Flow');
  const box = await screen.findByLabelText<HTMLInputElement>('Bo Lee');
  expect(box.checked).toBe(true);
  fireEvent.click(box);
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ service_id: 'svc_1', person_ids: [] });
  });
});
