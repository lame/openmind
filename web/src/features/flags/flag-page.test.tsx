// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import {
  flagHub,
  gradual,
  having,
  heading,
  members,
  setting,
} from '../../testing/harbour-flags.ts';
import { open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

type Flag = Schemas['FlagInfo'];
const SET = '/api/v1/flags/set';
const PLAN = '/api/v1/flags/plans/create';
const APPROVE = '/api/v1/flags/plans/approve';
const show = (flag: Flag, answers = {}, permissions?: Parameters<typeof flagHub>[1]) =>
  open('/marketing/flags/new-heading', {
    ...flagHub([flag], permissions),
    [SET]: {},
    [PLAN]: { flag_plan_id: 'fpl_1' },
    [APPROVE]: {},
    ...answers,
  });
const last = (sent: ReturnType<typeof open>, path: string) =>
  waitFor(() => {
    expect(sent.at(-1)?.path).toBe(path);
    return sent.at(-1)?.input;
  });

it('turns a flag off at once, against the setting that was on screen', async () => {
  const sent = show(heading);
  await press('Turn it off');
  expect(await screen.findByText('Everyone gets “As it is” at once.')).toBeTruthy();
  await type('Why', 'The heading is broken');
  await pressLast('Turn it off');
  expect(await last(sent, SET)).toEqual({
    key: 'new-heading',
    environment: 'live',
    steps: [{ type: 'turn_off' }],
    note: 'The heading is broken',
    version: 4,
    flag_version: 2,
  });
});

it('starts a gradual change in the usual steps now', async () => {
  const sent = show(heading);
  await press('Change: Everyone else');
  await type('They get', 'gradual');
  await press('Save');
  expect(await last(sent, SET)).toMatchObject({
    steps: [
      {
        type: 'set_otherwise',
        serve: {
          type: 'gradual',
          from: 'old',
          to: 'new',
          by: { kind: 'visitor', attribute: null },
          starts_at: '2027-01-05T14:00:00.000Z',
          steps: gradual.steps,
          held_at: null,
        },
      },
    ],
  });
});

it('plans a change for a time in the studio, and lets it begin then', async () => {
  const sent = show(heading);
  await press('Change: Everyone else');
  await type('They get', 'gradual');
  await type('How fast', 'quick');
  await type('When', 'at');
  await type('Day', '2027-01-11');
  await type('Time', '06:00');
  await press('Save');
  const at = '2027-01-11T11:00:00.000Z';
  expect(await last(sent, APPROVE)).toEqual({ flag_plan_id: 'fpl_1' });
  expect(sent.at(-2)?.path).toBe(PLAN);
  expect(sent.at(-2)?.input).toMatchObject({
    at,
    steps: [{ serve: { starts_at: at, steps: [{ minutes: 60 }, { minutes: 60 }] } }],
  });
});

it('keeps the start of a gradual change that is edited', async () => {
  const sent = show(having({ otherwise: gradual }));
  await press('Change: Everyone else');
  const second = within(await screen.findByRole('group', { name: 'Step 2' }));
  fireEvent.change(second.getByLabelText('How long'), { target: { value: '5' } });
  await press('Save');
  expect(await last(sent, SET)).toMatchObject({
    steps: [
      {
        serve: {
          starts_at: gradual.starts_at,
          steps: [gradual.steps[0], { share_bps: 5000, minutes: 7200 }],
        },
      },
    ],
  });
});

it('holds a gradual change, or goes back', async () => {
  const sent = show(having({ otherwise: gradual }));
  await press('Stand still: Everyone else');
  await pressLast('Stand still');
  expect(await last(sent, SET)).toMatchObject({ steps: [{ type: 'hold', rule_id: null }] });
  await press('Go back: Everyone else');
  await pressLast('Go back');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ steps: [{ type: 'go_back' }] });
  });
});

it('makes a rule, and asks for a number in both ways that a site may send it', async () => {
  const sent = show(heading);
  await press('Add a rule');
  await type('Name of the rule', 'Regulars');
  await type('What is asked', 'visits');
  await type('Values', '5\n\nmany');
  await type('Answer', 'yes');
  await type('Variation', 'new');
  await press('Save');
  expect(await last(sent, SET)).toMatchObject({
    steps: [
      {
        type: 'add_rule',
        place: null,
        rule: {
          name: 'Regulars',
          all: [
            {
              kind: 'visitor',
              attribute: 'visits',
              is: 'one_of',
              values: ['5', 5, 'many'],
              not: true,
            },
          ],
          serve: { type: 'one', variation: 'new' },
        },
      },
    ],
  });
  expect(JSON.stringify(sent.at(-1)?.input)).toMatch(/"id":"r-[0-9a-f]{8}"/);
});

it('changes a rule under its own id, and shares that leave one out', async () => {
  const sent = show(having({ rules: [members] }));
  expect(
    await screen.findByText(/^Members first: person\.level is one of these gold/),
  ).toBeTruthy();
  await press('Change: Members first');
  await type('They get', 'split');
  await type('Part for As it is', '0');
  await type('Part for Breathe', '100');
  await press('Save');
  expect(await last(sent, SET)).toMatchObject({
    steps: [
      {
        type: 'change_rule',
        rule: {
          id: 'r-members',
          all: members.all,
          serve: { type: 'split', shares: [{ variation: 'new', share_bps: 10_000 }] },
        },
      },
    ],
  });
});

it('asks for approval where someone may not change the live site', async () => {
  const sent = show(heading, {}, ['marketing.edit']);
  await press('Change: Everyone else');
  await type('Variation', 'new');
  await press('Save');
  expect(await last(sent, PLAN)).toMatchObject({ at: null, environment: 'live' });
});

it('lets the second person approve, and not the one who asked', async () => {
  const flag = { ...heading, two_people: true };
  const asked: Schemas['FlagPlanInfo'] = {
    flag_plan_id: 'fpl_1',
    key: 'new-heading',
    environment: 'live',
    steps: [{ type: 'set_otherwise', serve: { type: 'one', variation: 'new' } }],
    note: 'Ready',
    state: 'asked',
    at: null,
    made_by: 'per_2',
    made_by_name: 'Bo Lind',
    made_at: '2027-01-05T13:00:00Z',
    decided_by_name: null,
    ended_at: null,
  };
  const plans = (made_by: string) => ({
    '/api/v1/flags/plans': { items: [{ ...asked, made_by }] },
  });
  const sent = show(flag, plans('per_2'));
  expect(await screen.findByText('What those get whom no rule fits: Breathe')).toBeTruthy();
  await press('Approve');
  expect(await last(sent, APPROVE)).toEqual({ flag_plan_id: 'fpl_1' });
  cleanup();
  show(flag, plans('per_1'));
  await screen.findByRole('button', { name: 'Cancel the change' });
  expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
});

it('shows a trigger address once', async () => {
  const address = 'https://studio.example/hooks/flags/made-up';
  const sent = show(heading, {
    '/api/v1/flags/triggers/create': { flag_trigger_id: 'ftr_1', address },
  });
  await press('Make an address');
  await pressLast('Make an address');
  expect(await screen.findByText(address)).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({
    key: 'new-heading',
    environment: 'live',
    turns_on: false,
  });
  await pressLast('Close');
  await waitFor(() => {
    expect(screen.queryByText(address)).toBeNull();
  });
});

it('sets an earlier setting again', async () => {
  const before = { ...setting, is_on: false };
  const sent = show(heading, {
    '/api/v1/flags/history': {
      items: [
        {
          version: 3,
          setting: before,
          note: '',
          changed_by: null,
          changed_by_name: null,
          changed_at: '2027-01-04T15:00:00Z',
        },
      ],
    },
  });
  fireEvent.click(await screen.findByText('Show the changes'));
  expect(await screen.findByText('By itself')).toBeTruthy();
  fireEvent.click(await screen.findByRole('button', { name: /^Set this again/ }));
  await pressLast('Set this again');
  expect(await last(sent, SET)).toMatchObject({ steps: [{ type: 'replace', setting: before }] });
});

it('shows how a page uses it, also with a value that would end the script', async () => {
  const [old, other] = heading.variations;
  const variations = [{ key: 'old', name: '', value: '</script>' }, other ?? old].filter(
    (one) => one !== undefined,
  );
  show({ ...heading, variations });
  fireEvent.click(await screen.findByText('How a page uses it'));
  const code = (await screen.findByText(/openFlags\(/)).textContent;
  expect(code).toContain("from 'https://studio.example/embed/flags-v1.js'");
  expect(code).toContain('flags.value("new-heading", "\\u003c/script>")');
  expect(code.match(/<\/script>/g)).toHaveLength(1);
});

it('says whether pages still show it', async () => {
  const use = '/api/v1/flags/use';
  const day = (on: string, times: number) => ({ on, variation: 'new', times });
  show(heading, {
    [use]: {
      for_sites: true,
      last_said_on: '2027-01-04',
      items: [day('2027-01-03', 900), day('2027-01-04', 200)],
    },
  });
  fireEvent.click(await screen.findByText('Show the last 30 days'));
  const row = await screen.findByRole('row', { name: /Breathe/ });
  expect(within(row).getByText('1,100')).toBeTruthy();
  cleanup();
  show(heading, { [use]: { for_sites: true, last_said_on: null, items: [] } });
  fireEvent.click(await screen.findByText('Show the last 30 days'));
  expect(await screen.findByText(/^No page says yet/)).toBeTruthy();
});

it('offers no change to whoever may not make one', async () => {
  show(having({ otherwise: gradual, rules: [members] }), {}, ['company.edit']);
  await screen.findByText(/^Members first/);
  for (const name of [/^Change/, /^Turn it/, /^Go back/, /^Add a rule/, /^Make a/]) {
    expect(screen.queryByRole('button', { name })).toBeNull();
  }
});

const held = { ...gradual, held_at: '2027-01-05T03:00:00Z' };

it('leaves a change that stands still where it is when its rule gets another name', async () => {
  const sent = show(having({ rules: [{ ...members, serve: held }] }));
  await press('Change: Members first');
  expect(await screen.findByText(/^It stands still\. If it begins as before/)).toBeTruthy();
  await type('Name of the rule', 'Regulars');
  await press('Save');
  expect(await last(sent, SET)).toMatchObject({
    steps: [{ rule: { name: 'Regulars', serve: held } }],
  });
});

it('says of an earlier setting which steps it had, not who would have it today', async () => {
  const long_ago = { ...held, starts_at: '2026-11-01T02:00:00Z' };
  const change = {
    version: 3,
    setting: { ...setting, otherwise: long_ago },
    note: '',
    changed_by: null,
    changed_by_name: null,
    changed_at: '2026-11-01T02:00:00Z',
  };
  show(heading, { '/api/v1/flags/history': { items: [change] } });
  fireEvent.click(await screen.findByText('Show the changes'));
  fireEvent.click(await screen.findByText('What it was then'));
  const steps =
    /^From As it is to Breathe: 10% for 1 day, 50% for 3 days, then everyone\. It stood/;
  expect(await screen.findByText(steps)).toBeTruthy();
  fireEvent.click(await screen.findByRole('button', { name: /^Set this again/ }));
  expect(await screen.findByText(/now begins anew, with its first step/)).toBeTruthy();
});

it('says why nobody alone can replace the setting of a flag that needs two people', async () => {
  show({ ...heading, two_people: true, test: heading.live });
  await press('Copy from the test environment');
  expect(await screen.findByText(/^This flag needs two people/)).toBeTruthy();
});

it.each([
  ['text', ' Move\n with us '],
  ['data', '5'],
  ['data', 'abc'],
  ['number', 5],
] as const)('keeps the value of a %s when only the name changes: %j', async (value_kind, value) => {
  const variations = heading.variations.map((one) => ({ ...one, value }));
  const change = '/api/v1/flags/change';
  const sent = show({ ...heading, value_kind, variations }, { [change]: {} });
  await press('Change: New heading');
  fireEvent.change((await screen.findAllByLabelText('Name'))[0] ?? document.body, {
    target: { value: 'Heading' },
  });
  await press('Save');
  expect(await last(sent, change)).toMatchObject({ name: 'Heading', variations });
});

it('shows where a wrong share for everyone else is', async () => {
  show(heading, { [SET]: refused('wrong_fields', [{ field: 'otherwise', code: 'wrong_form' }]) });
  await press('Change: Everyone else');
  await type('They get', 'split');
  await press('Save');
  expect(await screen.findByText(/^Please check what they get/)).toBeTruthy();
});

it('lets a marketer cancel what is planned for the test environment', async () => {
  const plan: Schemas['FlagPlanInfo'] = {
    flag_plan_id: 'fpl_1',
    key: 'new-heading',
    environment: 'test',
    steps: [{ type: 'turn_on' }],
    note: '',
    state: 'planned',
    at: '2027-01-06T13:00:00Z',
    made_by: 'per_2',
    made_by_name: 'Bo Lind',
    made_at: '2027-01-05T13:00:00Z',
    decided_by_name: null,
    ended_at: null,
  };
  const cancel = '/api/v1/flags/plans/cancel';
  const answers = { '/api/v1/flags/plans': { items: [plan] }, [cancel]: {} };
  const sent = show(heading, answers, ['marketing.edit']);
  await type('Where', 'test');
  await press('Cancel the change');
  expect(await last(sent, cancel)).toEqual({ flag_plan_id: 'fpl_1' });
});

it('can set an archived flag, so that it fits again', async () => {
  show({ ...heading, state: 'archived' });
  expect(await screen.findByRole('button', { name: 'Change: Everyone else' })).toBeTruthy();
});
