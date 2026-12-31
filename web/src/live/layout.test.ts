import { expect, it } from 'vitest';
import type { Layout } from './kit.ts';
import {
  beside,
  forGuests,
  forSmallScreens,
  inHeader,
  OWN,
  withOurCaptions,
  withoutStageNews,
  withOwnLetters,
} from './layout.ts';

const JOINED = 'rtk-meeting[meeting=joined]';
const own: Layout = {
  root: {
    [JOINED]: ['rtk-header', 'rtk-stage', 'rtk-controlbar'],
    [`${JOINED}.activeSidebar.md`]: { add: ['rtk-sidebar'] },
    'div#controlbar-mobile': ['rtk-mic-toggle'],
    'div#header-right': ['rtk-clock'],
  },
  styles: { kept: { color: 'red' } },
  config: { notifications: { chat: true }, other: 1 },
};

it('gives the chat a button and a place of its own on a phone', () => {
  const { root, styles } = forSmallScreens(own);
  expect(root['div#controlbar-mobile']).toEqual(['rtk-chat-toggle', 'rtk-mic-toggle']);
  expect(root[`${JOINED}.activeSidebar.sm`]).toEqual({
    add: [['rtk-sidebar', { view: 'sidebar' }]],
  });
  expect(root).not.toHaveProperty([`${JOINED}.activeSidebar.md`]);
  expect(styles).toMatchObject({ kept: { color: 'red' }, 'rtk-sidebar.sm': { height: '55%' } });
});

it('gives guests our own buttons, and no settings', () => {
  const { root } = forGuests(own);
  expect(root['div#controlbar-center']).toEqual([
    OWN.microphone,
    OWN.camera,
    OWN.hand,
    'rtk-leave-button',
  ]);
  expect(root['div#controlbar-phone']).toHaveLength(6);
  expect(JSON.stringify(root)).not.toContain('settings');
});

it('puts ours beside the parts of the kit, also when it has other parts one day', () => {
  const hands = beside(own, { own: 'rtk-header', side: 'after', ours: [OWN.hands] });
  const all = beside(hands, { own: 'rtk-controlbar', side: 'before', ours: [OWN.captions] });
  expect(all.root[JOINED]).toEqual([
    'rtk-header',
    OWN.hands,
    'rtk-stage',
    OWN.captions,
    'rtk-controlbar',
  ]);
  expect(beside({ root: {} }, { own: 'rtk-header', side: 'after', ours: ['x'] })).toEqual({
    root: {},
  });
  const other = { root: { [JOINED]: ['new'] } };
  expect(beside(other, { own: 'gone', side: 'after', ours: ['x'] }).root[JOINED]).toEqual([
    'x',
    'new',
  ]);
  expect(inHeader(own, OWN.background).root['div#header-right']).toEqual([
    OWN.background,
    'rtk-clock',
  ]);
});

it('is quiet about the stage, and leaves the other news', () => {
  expect(withoutStageNews(own).config).toMatchObject({
    other: 1,
    notifications: { chat: true, stage_joined: false },
    notification_duration: { polls_new_poll: 10_000 },
  });
});

it('has one kind of captions, and asks no other company for letters', () => {
  const layout: Layout = {
    root: {
      ...own.root,
      'rtk-stage': { children: ['rtk-grid', 'rtk-transcripts'] },
      'rtk-more-toggle': [
        ['rtk-caption-toggle', { slot: 'x' }],
        ['rtk-ai-toggle', { slot: 'y' }],
      ],
    },
    designTokens: { googleFont: 'Inter', spacingBase: 4 },
  };
  const { root } = withOurCaptions(layout);
  expect(root['rtk-stage']).toEqual({ children: ['rtk-grid'] });
  expect(root['rtk-more-toggle']).toEqual([['rtk-ai-toggle', { slot: 'y' }]]);
  expect(root[JOINED]).toContain(OWN.captions);
  expect(withOwnLetters(layout).designTokens).toEqual({
    spacingBase: 4,
    fontFamily: 'system-ui, sans-serif',
  });
});
