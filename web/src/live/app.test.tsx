// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { connect, type Schemas } from '../api/client.ts';
import { StandInMeeting, standInKit } from '../testing/live-kit.ts';
import { type Answers, device, refused, type Sent, server } from '../testing/screen.tsx';
import { LiveApp } from './app.tsx';
import { linkIn } from './link.ts';
import { loadSpoken } from './words.ts';

const ENTER = '/api/v1/live/enter';
const HOST_HERE = '/api/v1/live/host-is-here';
const TROUBLE = '/api/v1/live/trouble';
const done = {};

const event: Schemas['LiveEventInfo'] = {
  kind: 'webinar',
  copy: { en: { title: 'Sleep better', description: '', handout: null } },
  language: 'en',
  company: 'Harbour Yoga',
  starts_at: '2027-01-05T14:30:00Z',
  ends_at: '2027-01-05T15:30:00Z',
  opens_at: '2027-01-05T14:20:00Z',
  now: '2027-01-05T14:00:00Z',
  time_zone: 'America/New_York',
};
const entry = (more: Partial<Schemas['LiveEntry']>): Schemas['LiveEntry'] => ({
  state: 'open',
  role: 'guest',
  name: 'Bea',
  name_refused: false,
  event,
  pass: null,
  elsewhere: null,
  invite_link: null,
  cannot_come: false,
  came: false,
  gift: null,
  ...more,
});
const early = entry({ state: 'early' });
const opened = entry({ pass: 'pass_1' });

let meeting = new StandInMeeting();
let clock = Date.parse('2027-01-05T14:00:00Z');

async function visit(hash: string, answers: Answers, more: Partial<typeof device> = {}) {
  const kit = standInKit(meeting);
  const { send, sent } = server(answers);
  const forgetStop = vi.fn();
  render(
    <LiveApp
      api={connect(send)}
      page={linkIn(hash)}
      platform={{ ...device, now: () => new Date(clock), ...more }}
      spoken={await loadSpoken('en')}
      kit={kit}
      forgetStop={forgetStop}
    />,
  );
  await pass(0);
  return { sent, asked: kit.asked, forgetStop };
}

/** Lets time go by, on the wall and in the page. */
const pass = (milliseconds: number) =>
  act(async () => {
    clock += milliseconds;
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
const click = async (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
  await pass(0);
};
const heading = () => screen.getByRole('heading', { level: 1 }).textContent;
/** What one of our elements shows inside of the kit's room. */
const inside = (name: string) => {
  const place = document.querySelector(name)?.shadowRoot?.querySelector('.place');
  return place instanceof HTMLElement ? within(place) : expect.fail(`no ${name}`);
};
const tapped = async (name: string, button: string) => {
  fireEvent.click(inside(name).getByRole('button', { name: button }));
  await pass(0);
};
const paths = (sent: readonly Sent[]) => sent.map(({ path }) => path);

beforeEach(() => {
  vi.useFakeTimers();
  meeting = new StandInMeeting();
  clock = Date.parse('2027-01-05T14:00:00Z');
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it('waits with a guest, and goes in by itself when the time has come', async () => {
  // The phone is two minutes behind the server.
  clock -= 120_000;
  const { sent, asked } = await visit('#own.link', { [ENTER]: [early, early, opened] });
  expect(heading()).toBe('Sleep better');
  expect(screen.getByText('30 minutes')).toBeDefined();
  await pass(15_000);
  expect(paths(sent)).toEqual([ENTER, ENTER]);
  await pass(15_000);
  expect(asked).toEqual([{ authToken: 'pass_1', defaults: { audio: false, video: false } }]);
  expect(meeting.self.roomJoined).toBe(true);
  // No door: they were there already.
  expect(screen.queryByRole('heading', { level: 1 })).toBeNull();
  expect(sent[0]?.input).toEqual({ link: 'own.link', name: null });
});

it('tells a guest who is days early when to come back', async () => {
  const late = {
    ...event,
    starts_at: '2027-01-07T14:30:00Z',
    opens_at: '2027-01-07T14:20:00Z',
    ends_at: '2027-01-07T15:30:00Z',
  };
  await visit('#own.link', { [ENTER]: entry({ state: 'early', event: late }) });
  expect(screen.getByText('2 days')).toBeDefined();
  expect(screen.getByText(/Your place is saved\. .* January 7.*You get a reminder/)).toBeDefined();
});

it('shows a door with one button to whoever comes when it is on', async () => {
  await visit('#own.link', { [ENTER]: opened });
  expect(heading()).toBe('Sleep better');
  expect(meeting.self.roomJoined).toBe(false);
  await click('Join');
  expect(meeting.self.roomJoined).toBe(true);
  expect(inside('om-microphone').getByRole('button', { name: 'Mic off' })).toBeDefined();
  expect(document.querySelector('om-hands')).toBeNull();
});

it('lets a guest speak and raise a hand from inside the room', async () => {
  await visit('#own.link', { [ENTER]: opened });
  await click('Join');
  await tapped('om-hand', 'Raise hand');
  expect(inside('om-hand').getByRole('button', { name: 'Lower hand' })).toBeDefined();
  await tapped('om-microphone', 'Mic off');
  expect(meeting.stage.status).toBe('ON_STAGE');
  expect(inside('om-microphone').getByRole('button', { name: 'Mic on' })).toBeDefined();
  expect(inside('om-hand').getByRole('button', { name: 'Raise hand' })).toBeDefined();
});

it('keeps a guest from pinning a message for everyone', async () => {
  await visit('#own.link', { [ENTER]: opened });
  await click('Join');
  expect(await meeting.chat.pin()).toBeUndefined();
});

it('opens the room for the host, who lets guests in before the time and sends the link on', async () => {
  const host = entry({
    role: 'host',
    pass: 'pass_h',
    invite_link: 'all.link',
    event: { ...event, kind: 'meeting' },
  });
  const { sent, asked } = await visit('#host.link', {
    [ENTER]: host,
    [HOST_HERE]: done,
    '/api/v1/live/invite': [done, refused('wrong_fields'), refused('too_many_requests')],
  });
  expect(asked[0]?.overrides?.simulcastConfig.encodings).toHaveLength(2);
  await act(() => meeting.join());
  await pass(60_000);
  expect(paths(sent).filter((path) => path === HOST_HERE)).toHaveLength(3);
  expect(meeting.self.pinned).toBe(1);

  const invite = inside('om-invite');
  expect(invite.getByLabelText('Link for guests: send this one')).toHaveProperty(
    'value',
    'https://studio.example/live#all.link',
  );
  await tapped('om-invite', 'Copy the link for guests');
  expect(invite.getByText('Copied. Paste it in a message.')).toBeDefined();
  const mail = invite.getByLabelText('Or email it to someone');
  for (const said of ['On its way to gus@example.com.', /not an email address/, /No more emails/]) {
    fireEvent.change(mail, { target: { value: 'gus@example.com' } });
    await tapped('om-invite', 'Send the invitation');
    expect(invite.getByText(said)).toBeDefined();
  }
  // From the opening time on, everyone gets in without the host.
  await pass(20 * 60_000);
  const count = sent.length;
  await pass(60_000);
  expect(sent).toHaveLength(count);
});

it('shows the host whose hand is up, and the captions to stop for all', async () => {
  await visit('#host.link', { [ENTER]: entry({ role: 'host', pass: 'p' }), [HOST_HERE]: done });
  meeting.comes({ id: 'p1', name: 'Gus' });
  await act(async () => {
    await meeting.shared.get('raisedHands')?.set('p1', { on: 1 });
    meeting.ai.say('transcript', { id: 'a', peerId: 'p1', name: 'Gus', transcript: 'Hello all' });
  });
  await tapped('om-hands', 'Lower the hand of Gus');
  expect(inside('om-hands').queryByRole('button')).toBeNull();
  const captions = inside('om-captions');
  expect(captions.queryByText('Hello all')).toBeNull();
  await tapped('om-captions', 'Show captions');
  expect(captions.getByText('Hello all')).toBeDefined();
  await tapped('om-captions', 'Stop captions for everyone');
  expect(captions.queryByText('Hello all')).toBeNull();
  expect(captions.getByRole('button', { name: 'Start captions for everyone' })).toBeDefined();
});

it('asks for a name where one link is for everyone, and keeps it for a reload', async () => {
  const shared = { ...event, kind: 'meeting' as const };
  const kept = vi.fn();
  const { sent } = await visit(
    '#all.link',
    {
      [ENTER]: [
        entry({ state: 'needs_name', event: shared }),
        entry({ state: 'needs_name', event: shared, name_refused: true }),
        entry({ event: shared, pass: 'pass_2' }),
      ],
    },
    { kept: { put: kept, take: () => null } },
  );
  await click('Join');
  expect(screen.getByText('Type your name.')).toBeDefined();
  fireEvent.change(screen.getByLabelText('Your name'), { target: { value: 'Harbour' } });
  await click('Join');
  expect(screen.getByText(/We cannot use that name/)).toBeDefined();
  fireEvent.change(screen.getByLabelText('Your name'), { target: { value: ' Gus ' } });
  await click('Join');
  expect(sent.at(-1)?.input).toEqual({ link: 'all.link', name: 'Gus' });
  expect(kept).toHaveBeenLastCalledWith('live-name', 'Gus');
  // That press was enough.
  expect(meeting.self.roomJoined).toBe(true);
});

it('keeps trying while the room is not ready, and then says so', async () => {
  const { sent } = await visit('#own.link', { [ENTER]: entry({ state: 'try_again' }) });
  expect(heading()).toBe('The room is not ready yet');
  for (let turn = 1; turn < 6; turn += 1) {
    await pass(15_000);
  }
  expect(sent).toHaveLength(6);
  expect(heading()).toBe('We could not open the room');
  await click('Try again');
  expect(sent).toHaveLength(7);
});

it('offers the way back to whoever leaves early or loses the room', async () => {
  const { sent } = await visit('#own.link', { [ENTER]: opened, [TROUBLE]: done });
  await click('Join');
  clock = Date.parse('2027-01-05T14:40:00Z');
  await act(() => meeting.leave());
  expect(heading()).toBe('It is still going on');
  await click('Go back in');
  await click('Join');
  await act(() => meeting.out('disconnected'));
  expect(heading()).toBe('We could not open the room');
  expect(sent.at(-1)).toMatchObject({ path: TROUBLE, input: { link: 'own.link', what: 'drop' } });
});

it('leads the last guests out when the host is gone after the end', async () => {
  await visit('#own.link', { [ENTER]: opened });
  meeting.comes({ id: 'h', userId: 'h', presetName: 'openmind-host' });
  meeting.comes({ id: 'k', userId: 'k', presetName: 'openmind-helper' });
  await click('Join');
  clock = Date.parse('2027-01-05T15:31:00Z');
  await pass(60_000);
  expect(meeting.self.roomJoined).toBe(true);
  meeting.others.shift();
  await pass(50_000);
  expect(meeting.self.roomJoined).toBe(true);
  await pass(10_000);
  expect(meeting.self.roomJoined).toBe(false);
  expect(heading()).toBe('Thank you for being here');
});

it('gives a gift to whoever stayed, once they agree to news', async () => {
  const gift = {
    name: { en: 'A free class' },
    stays_for: 30,
    only_new: true,
    from: '2027-01-05T15:00:00Z',
    needs_news: true,
    claim: 'not_asked' as const,
  };
  const { sent } = await visit('#own.link', {
    [ENTER]: [
      { ...opened, gift },
      { ...opened, gift, event: { ...event, now: '2027-01-05T14:40:00Z' } },
    ],
    '/api/v1/live/gift': { needs_news: false },
  });
  await click('Join');
  clock = Date.parse('2027-01-05T14:40:00Z');
  await act(() => meeting.leave());
  expect(screen.queryByText('For you: A free class')).toBeNull();
  await click('Go back in');
  await click('Join');
  clock = Date.parse('2027-01-05T15:31:00Z');
  await act(() => meeting.out('ended'));
  expect(screen.getByText('For you: A free class')).toBeDefined();
  await click('I would like it');
  expect(screen.getByText(/Please tick the box/)).toBeDefined();
  const words = 'Send me news and offers by email. I can stop them at any time.';
  fireEvent.click(screen.getByLabelText(words));
  await click('I would like it');
  expect(sent.at(-1)?.input).toEqual({ link: 'own.link', news_words: words });
  expect(screen.getByText('We have your request')).toBeDefined();
});

it('asks before it frees a place, and takes it back', async () => {
  const LEAVE = '/api/v1/live/cannot-come';
  const { sent, forgetStop } = await visit('#own.link&stop=1', { [ENTER]: early, [LEAVE]: done });
  expect(sent).toEqual([]);
  await click('I can’t come');
  expect(heading()).toBe('Thank you for telling us');
  expect(forgetStop).toHaveBeenCalled();
  await click('I can come after all');
  expect(sent.map(({ input }) => input)).toEqual([
    { link: 'own.link', cannot_come: true },
    { link: 'own.link', cannot_come: false },
    { link: 'own.link', name: null },
  ]);
  expect(heading()).toBe('Sleep better');
});

it.each([
  ['unknown', 'This room opens with a link of your own'],
  ['gone', 'This is over'],
  ['called_off', 'This was called off'],
  ['over', 'We missed you'],
] as const)('says what is the matter with a link that is %s', async (state, title) => {
  await visit('#own.link', { [ENTER]: entry({ state }) });
  expect(heading()).toBe(title);
});

it('sends people to a room elsewhere, and says when there is no link at all', async () => {
  const address = 'https://meet.example.com/1';
  await visit('#own.link', { [ENTER]: entry({ state: 'elsewhere', elsewhere: address }) });
  expect(screen.getByRole('link', { name: 'Go to the room' })).toHaveProperty('href', address);
  cleanup();
  const { sent } = await visit('', {});
  expect(heading()).toBe('This room opens with a link of your own');
  expect(sent).toEqual([]);
});

it('tells us when a kit that does not load keeps someone out', async () => {
  const broken = new StandInMeeting();
  vi.spyOn(broken, 'join').mockRejectedValue(new Error('no'));
  meeting = broken;
  const { sent } = await visit('#own.link', { [ENTER]: opened, [TROUBLE]: done });
  await click('Join');
  expect(heading()).toBe('We could not open the room');
  expect(sent.at(-1)?.input).toEqual({ link: 'own.link', what: 'join' });
});
