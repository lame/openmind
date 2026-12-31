// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { StandInMeeting, standInKit } from '../testing/live-kit.ts';
import { Backgrounds } from './background.ts';
import { Captions } from './captions.ts';
import { Hands } from './hands.ts';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});
const settle = () => vi.advanceTimersByTimeAsync(0);
const lasting = () => {
  const kept = new Map<string, string>();
  return {
    read: (name: string) => kept.get(name) ?? null,
    put: (name: string, text: string) => void kept.set(name, text),
    drop: (name: string) => void kept.delete(name),
  };
};
const said = (text: string, more: object = {}) => ({
  id: text,
  peerId: 'p1',
  name: 'Dana',
  transcript: text,
  isPartialTranscript: false,
  ...more,
});

it('lists the hands of whoever is there, the first one first', async () => {
  const meeting = new StandInMeeting();
  meeting.comes({ id: 'p1', name: 'Gus' });
  meeting.comes({ id: 'p2', name: 'Ivy' });
  let time = 100;
  const hands = new Hands(meeting, () => new Date(time));
  await settle();
  const store = meeting.shared.get('raisedHands');
  await store?.set('p2', { on: 50 });
  await store?.set('p1', { on: 70 });
  await store?.set('gone', { on: 1 });
  await store?.set('odd', 'x');
  expect(await hands.toggleOwn()).toBe(true);
  expect(hands.up.now().map(({ name }) => name)).toEqual(['Ivy', 'Gus', 'Bea']);
  hands.lower('p2');
  time = 200;
  await settle();
  expect(hands.up.now().map(({ name }) => name)).toEqual(['Gus', 'Bea']);
  // Whoever speaks needs no hand any more.
  await meeting.self.enableAudio();
  await settle();
  expect(hands.up.now().map(({ name }) => name)).toEqual(['Gus']);
});

it('says when a hand did not go up, and tries anew at the next press', async () => {
  const meeting = new StandInMeeting();
  const create = vi.spyOn(meeting.stores, 'create').mockRejectedValue(new Error('not yet'));
  const hands = new Hands(meeting, () => new Date(1));
  await settle();
  expect(await hands.toggleOwn()).toBe(false);
  create.mockRestore();
  expect(await hands.toggleOwn()).toBe(true);
  expect(hands.up.now()).toEqual([{ id: 'peer_own', name: 'Bea', isOwn: true }]);
});

it('shows a sentence as it grows, puts the words of one person together, and clears in silence', async () => {
  const meeting = new StandInMeeting();
  const captions = new Captions(meeting, { lasting: lasting(), startsOn: true });
  await settle();
  expect(captions.state.now().isThere).toBe(false);
  meeting.ai.say('transcript', said('Good', { id: 'a', isPartialTranscript: true }));
  meeting.ai.say('transcript', said('Good morning.', { id: 'a' }));
  meeting.ai.say('transcript', said('Sit down.', { id: 'b' }));
  meeting.ai.say('transcript', said('Hello', { id: 'c', peerId: 'p2', name: 'Gus' }));
  meeting.ai.say('transcript', said('  '));
  expect(captions.state.now().turns).toEqual([
    { name: 'Dana', text: 'Good morning. Sit down.' },
    { name: 'Gus', text: 'Hello' },
  ]);
  await vi.advanceTimersByTimeAsync(6_000);
  expect(captions.state.now()).toMatchObject({ isThere: true, turns: [] });
});

it('keeps the end of a very long sentence, and only the last lines', async () => {
  const meeting = new StandInMeeting();
  const captions = new Captions(meeting, { lasting: lasting(), startsOn: true });
  meeting.ai.say('transcript', said(`${'word '.repeat(200)}end`));
  expect(captions.state.now().turns[0]?.text.length).toBeLessThanOrEqual(400);
  expect(captions.state.now().turns[0]?.text).toMatch(/^word .* end$/);
  for (const at of [1, 2, 3, 4, 5, 6, 7, 8]) {
    meeting.ai.say('transcript', said(`t${at}`, { peerId: `p${at}`, name: `N${at}` }));
  }
  expect(captions.state.now().turns).toHaveLength(6);
  await settle();
});

it('remembers who wants no captions, and stops them for everyone', async () => {
  const kept = lasting();
  const meeting = new StandInMeeting();
  const captions = new Captions(meeting, { lasting: kept, startsOn: true });
  captions.toggle();
  expect(new Captions(meeting, { lasting: kept, startsOn: true }).state.now().isOn).toBe(false);
  meeting.ai.say('transcript', said('Hello'));
  await captions.toggleForAll();
  expect(captions.state.now()).toMatchObject({ isStopped: true, turns: [] });
  meeting.ai.say('transcript', said('Still there'));
  expect(captions.state.now().turns).toEqual([]);
  await captions.toggleForAll();
  expect(captions.state.now().isStopped).toBe(false);
});

it('changes the background only when the new one is ready, and says what the camera shows', async () => {
  const meeting = new StandInMeeting();
  const { loadBackdrop } = standInKit(meeting);
  const backgrounds = new Backgrounds(meeting, {
    load: loadBackdrop,
    origin: 'https://studio.example',
  });
  expect(backgrounds.state.now().isThere).toBe(false);
  await settle();
  expect(backgrounds.state.now().isThere).toBe(true);
  await backgrounds.choose('blur');
  expect(meeting.self.changes).toEqual(['blur 50']);
  await backgrounds.choose('warm');
  expect(meeting.self.changes).toEqual(['https://studio.example/live-backgrounds/warm.webp']);
  vi.spyOn(meeting.self, 'addVideoMiddleware').mockResolvedValue({ success: false });
  await backgrounds.choose('cool');
  // The old one had already gone, and nothing pretends that it is still there.
  expect(backgrounds.state.now()).toMatchObject({ chosen: 'none', hasFailed: true, isBusy: false });
  await backgrounds.choose('none');
  expect(meeting.self.changes).toEqual([]);
});

it('has no button where the browser can do no background', async () => {
  const backgrounds = new Backgrounds(new StandInMeeting(), {
    load: () => Promise.reject(new Error('no file')),
    origin: '',
  });
  await settle();
  expect(backgrounds.state.now().isThere).toBe(false);
});
