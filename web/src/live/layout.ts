import type { Layout } from './kit.ts';

/** Our own elements in the room of the kit, by the names that stand in its layout. */
export const OWN = {
  microphone: 'om-microphone',
  camera: 'om-camera',
  hand: 'om-hand',
  hands: 'om-hands',
  invite: 'om-invite',
  captions: 'om-captions',
  background: 'om-background',
} as const;

const JOINED = 'rtk-meeting[meeting=joined]';
const GUEST_TOGGLES = [OWN.microphone, OWN.camera, OWN.hand];

const listed = (layout: Layout, place: string): readonly unknown[] | undefined => {
  const found: unknown = layout.root[place];
  return Array.isArray(found) ? found : undefined;
};
const withRoot = (layout: Layout, more: Readonly<Record<string, unknown>>): Layout => ({
  ...layout,
  root: { ...layout.root, ...more },
});
const withStyles = (layout: Layout, more: Readonly<Record<string, unknown>>): Layout => ({
  ...layout,
  styles: { ...layout.styles, ...more },
});

/**
 * On small screens the kit hides the chat in a menu, and lays the open chat over the whole picture.
 * Here the chat has a button of its own, and opens under the picture on an upright phone and beside
 * it on anything wider.
 */
export function forSmallScreens(layout: Layout): Layout {
  const bar = 'div#controlbar-mobile';
  const kept = Object.entries(layout.root).filter(
    ([place]) => place !== `${JOINED}.activeSidebar.md`,
  );
  const row = listed(layout, bar);
  const root = {
    ...Object.fromEntries(kept),
    ...(row === undefined ? {} : { [bar]: ['rtk-chat-toggle', ...row] }),
    [`${JOINED}.activeSidebar.sm`]: { add: [['rtk-sidebar', { view: 'sidebar' }]] },
  };
  return withStyles(
    { ...layout, root },
    {
      'rtk-sidebar.sm': {
        flex: '0 0 55%',
        height: '55%',
        maxWidth: 'none',
        margin: '0',
        borderRadius: '0',
        boxShadow: 'none',
      },
    },
  );
}

/**
 * A guest watches, writes, votes, and turns their own microphone and camera on and off. The kit's
 * own bar would also hold settings, and on a phone a menu with the chat a second time.
 */
export function forGuests(layout: Layout): Layout {
  const sized = (size: string) => GUEST_TOGGLES.map((name) => [name, { size }]);
  const root = withRoot(layout, {
    'div#controlbar-mobile': [
      ...sized('md'),
      'rtk-chat-toggle',
      'rtk-polls-toggle',
      'rtk-fullscreen-toggle',
      'rtk-leave-button',
    ],
    'div#controlbar-left': ['rtk-fullscreen-toggle'],
    'div#controlbar-center': [...GUEST_TOGGLES, 'rtk-leave-button'],
    'div#controlbar-right': ['rtk-chat-toggle', 'rtk-polls-toggle'],
    'rtk-controlbar.sm': ['div#controlbar-phone'],
    'div#controlbar-phone': [
      ...sized('sm'),
      'rtk-chat-toggle',
      'rtk-polls-toggle',
      'rtk-leave-button',
    ],
  });
  // Six buttons of 44 pixels, the smallest size that is easy to touch, fit on 320 pixels.
  return withStyles(root, {
    'div#controlbar-phone': {
      display: 'flex',
      flex: '1',
      alignItems: 'center',
      justifyContent: 'space-evenly',
      '--rtk-space-14': '44px',
    },
  });
}

const inside = (value: unknown): Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null ? { ...value } : {};

/**
 * The page of the host answers each request for the stage in a moment, so what the kit says about
 * them is only noise. Its two seconds for a new poll are easily missed.
 */
export function withoutStageNews(layout: Layout): Layout {
  const { config } = layout;
  return {
    ...layout,
    config: {
      ...config,
      notifications: {
        ...inside(config?.['notifications']),
        stage_requested_to_join: false,
        stage_joined: false,
        stage_request_accepted: false,
        stage_request_rejected: false,
        stage_new_request_received: false,
        stage_invite_sent: false,
      },
      notification_duration: {
        ...inside(config?.['notification_duration']),
        polls_new_poll: 10_000,
      },
    },
  };
}

/** The kit has captions of its own. They can't be stopped for everyone, so ours take their place. */
const REPLACED = new Set(['rtk-transcripts', 'rtk-caption-toggle']);
const nameOf = (one: unknown): unknown => (Array.isArray(one) ? one[0] : one);

function withoutReplaced(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.filter((one: unknown) => !REPLACED.has(String(nameOf(one)))).map(withoutReplaced);
  }
  return typeof value === 'object' && value !== null
    ? Object.fromEntries(Object.entries(value).map(([name, one]) => [name, withoutReplaced(one)]))
    : value;
}

export const withOurCaptions = (layout: Layout): Layout =>
  beside(
    {
      ...layout,
      root: Object.fromEntries(
        Object.entries(layout.root).map(([place, one]) => [place, withoutReplaced(one)]),
      ),
    },
    { own: 'rtk-controlbar', side: 'before', ours: [OWN.captions] },
  );

/** The letters of the reader's own device. The kit would ask another company for its own. */
export const withOwnLetters = (layout: Layout): Layout => ({
  ...layout,
  designTokens: {
    ...layout.designTokens,
    googleFont: undefined,
    fontFamily: 'system-ui, sans-serif',
  },
});

/** Puts ours right before or after one of its own in the joined room, so that they stay in full screen. */
export function beside(
  layout: Layout,
  { own, side, ours }: { own: string; side: 'before' | 'after'; ours: readonly string[] },
): Layout {
  const joined = listed(layout, JOINED);
  if (joined === undefined) {
    return layout;
  }
  const at = joined.indexOf(own);
  const place = at + (side === 'after' || at < 0 ? 1 : 0);
  return withRoot(layout, { [JOINED]: joined.toSpliced(place, 0, ...ours) });
}

/** A button beside the clock. On a phone the bar below has no room left. */
export function inHeader(layout: Layout, name: string): Layout {
  const place = 'div#header-right';
  const own = listed(layout, place);
  return own === undefined ? layout : withRoot(layout, { [place]: [name, ...own] });
}
