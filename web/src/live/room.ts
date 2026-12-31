import type { LiveTexts } from '../i18n/room.ts';
import type { Platform } from '../platform/platform.ts';
import { Backgrounds } from './background.ts';
import { Captions } from './captions.ts';
import { Hands } from './hands.ts';
import { quietly } from './held.ts';
import type { Backdrop, Kit, Meeting } from './kit.ts';
import { textOf } from './kit.ts';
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
import { hideEmptyPins, withoutPins } from './pins.ts';
import { type Devices, devicesOf, letAllSpeak } from './stage.ts';

/**
 * The host sends the picture in 1080 and 720 lines, and nothing smaller. The service gives a viewer
 * the smallest size it gets and seldom moves them up, so with the three sizes of the kit everyone saw
 * a small one.
 */
const SIZES = [
  { rid: 'f', scaleResolutionDownBy: 1, scalabilityMode: 'L1T3', maxBitrate: 5_000_000 },
  { rid: 'h', scaleResolutionDownBy: 1.5, scalabilityMode: 'L1T3', maxBitrate: 2_000_000 },
];
/** How often we look whether anyone still runs it, and how often in a row nobody may. */
const LOOK = 10_000;
const MOST_EMPTY_LOOKS = 6;

export interface InviteFrom {
  readonly link: string;
  readonly copy: Platform['copy'];
  readonly send: (email: string) => Promise<'sent' | 'address' | 'too-many' | 'not-sent'>;
}

/** What our own elements in the room are drawn from. */
export interface InRoom {
  readonly texts: LiveTexts['page']['room'];
  readonly icons: Readonly<Record<string, string>>;
  readonly runsIt: boolean;
  readonly hands: Hands;
  readonly captions: Captions;
  /** Only for guests. Whoever runs it has the buttons of the kit. */
  readonly devices: Devices | undefined;
  readonly backgrounds: Backgrounds | undefined;
  readonly invite: (InviteFrom & { readonly startsOpen: boolean }) | undefined;
}

export interface RoomAsk {
  readonly pass: string;
  readonly role: 'host' | 'helper' | 'guest';
  readonly texts: LiveTexts;
  readonly place: HTMLElement;
  readonly invite: InviteFrom | undefined;
  /** Whether its planned end has passed. */
  readonly isOver: () => boolean;
  /** Shows one button, and waits for the press. A phone plays no sound before one. */
  readonly door: (() => Promise<void>) | undefined;
  readonly onIn: () => void;
  readonly onShown: () => void;
  readonly onOut: (how: 'left' | 'ended' | 'lost') => void;
  readonly platform: Pick<Platform, 'lasting' | 'origin' | 'now'>;
}

export interface Parts {
  readonly loadKit: () => Promise<Kit>;
  readonly loadBackdrop: () => Promise<Backdrop>;
  /** Makes our own elements known, and has them draw this room. */
  readonly draw: (room: InRoom) => void;
}

/** The host's own picture is the large one, until someone chooses another. */
function pinOnce({ self }: Meeting): void {
  let isDone = false;
  const pin = () => {
    if (!isDone) {
      isDone = true;
      quietly(() => self.pin());
    }
  };
  if (self.roomJoined) {
    pin();
  } else {
    self.on('roomJoined', pin);
  }
}

/**
 * The host may leave without closing the room for everyone. After the planned end nobody sits in an
 * empty room: one minute without anyone who runs it, and the guest is led out.
 */
function leaveWhenOver(meeting: Meeting, isOver: () => boolean): void {
  const { self, participants } = meeting;
  let empty = 0;
  const watching = setInterval(() => {
    // Hosts and guests come in with roles of different names, and we are a guest.
    const isRun = participants.joined
      .toArray()
      .some(({ presetName }) => presetName !== self.presetName && !isHelper(presetName));
    empty = isRun || !isOver() ? 0 : empty + 1;
    if (empty >= MOST_EMPTY_LOOKS) {
      clearInterval(watching);
      quietly(() => meeting.leave());
    }
  }, LOOK);
  self.on('roomLeft', () => {
    clearInterval(watching);
  });
}
const isHelper = (preset: string | undefined): boolean => preset?.includes('helper') === true;

function layoutFor(kit: Kit, room: InRoom): ReturnType<Kit['layout']> {
  let layout = withoutStageNews(forSmallScreens(kit.layout()));
  if (room.backgrounds !== undefined) {
    layout = inHeader(layout, OWN.background);
  }
  if (room.runsIt) {
    const ours = room.invite === undefined ? [OWN.hands] : [OWN.invite, OWN.hands];
    layout = beside(layout, { own: 'rtk-header', side: 'after', ours });
  } else {
    layout = forGuests(layout);
  }
  return withOwnLetters(withOurCaptions(layout));
}

/** Puts the room of the kit on the page. */
async function mount(ask: RoomAsk, meeting: Meeting, kit: Kit, draw: (view: Element) => InRoom) {
  const view = document.createElement('rtk-meeting');
  view.setAttribute('show-setup-screen', String(ask.role === 'host'));
  // It looks for letters as soon as it stands there.
  Object.assign(view, { config: withOwnLetters(kit.layout()) });
  ask.place.append(view);
  // As it starts, the element would replace our layout with one made from the role. So ours goes in
  // once it has started, and the meeting last.
  await customElements.whenDefined('rtk-meeting');
  const isReady: unknown = Reflect.get(view, 'componentOnReady');
  if (typeof isReady === 'function') {
    await Reflect.apply(isReady, view, []);
  }
  const room = draw(view);
  Object.assign(view, { loadConfigFromPreset: false, t: kit.words(ask.texts.kit) });
  Object.assign(view, { config: layoutFor(kit, room) });
  Object.assign(view, { meeting });
}

const iconsOf = (view: Element): Readonly<Record<string, string>> => {
  const icons: unknown = Reflect.get(view, 'iconPack');
  return Object.fromEntries(
    Object.entries(typeof icons === 'object' && icons !== null ? icons : {}).filter(
      (one): one is [string, string] => typeof one[1] === 'string',
    ),
  );
};

function prepare(meeting: Meeting, role: RoomAsk['role']): void {
  if (role === 'host') {
    letAllSpeak(meeting);
    pinOnce(meeting);
  }
  if (role === 'guest') {
    withoutPins(meeting);
  }
}

/** Opens the room for one person. It throws if they do not get in. */
export async function openRoom(
  ask: RoomAsk,
  { loadKit, loadBackdrop, draw }: Parts,
): Promise<void> {
  const { role, platform } = ask;
  const kit = await loadKit();
  const meeting = await kit.open({
    authToken: ask.pass,
    ...(role === 'host'
      ? { overrides: { simulcastConfig: { encodings: SIZES } } }
      : { defaults: { audio: false, video: false } }),
  });
  const { self } = meeting;
  const runsIt = role !== 'guest';
  prepare(meeting, role);
  hideEmptyPins(meeting, platform.now);
  self.on('roomJoined', ask.onIn);
  self.on('roomLeft', (said) => {
    ask.place.replaceChildren();
    const state = textOf(said, 'state');
    const isLost = state === 'disconnected' || state === 'failed';
    ask.onOut(isLost ? 'lost' : state === 'left' ? 'left' : 'ended');
  });
  const parts = {
    texts: ask.texts.page.room,
    runsIt,
    hands: new Hands(meeting, platform.now),
    captions: new Captions(meeting, { lasting: platform.lasting, startsOn: role !== 'host' }),
    devices: runsIt ? undefined : devicesOf(meeting),
  };
  if (role !== 'host') {
    await ask.door?.();
    await meeting.join();
  }
  if (!runsIt) {
    leaveWhenOver(meeting, ask.isOver);
  }
  const hasCamera = self.permissions.canProduceVideo !== 'NOT_ALLOWED';
  await mount(ask, meeting, kit, (view) => {
    const room: InRoom = {
      ...parts,
      icons: iconsOf(view),
      backgrounds: hasCamera
        ? new Backgrounds(meeting, { load: loadBackdrop, origin: platform.origin })
        : undefined,
      invite: ask.invite && {
        ...ask.invite,
        startsOpen: meeting.participants.joined.toArray().length === 0,
      },
    };
    draw(room);
    return room;
  });
  ask.onShown();
}
