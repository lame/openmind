import type { Backdrop, Kit, Meeting, Own, Shared, Someone, Speaks, Stage } from '../live/kit.ts';

type Hear = (said: unknown) => void;

class Voice implements Speaks {
  readonly #ears = new Map<string, Set<Hear>>();
  on(event: string, hear: Hear) {
    this.#ears.set(event, (this.#ears.get(event) ?? new Set()).add(hear));
  }
  removeListener(event: string, hear: Hear) {
    this.#ears.get(event)?.delete(hear);
  }
  say(event: string, said?: unknown) {
    for (const hear of [...(this.#ears.get(event) ?? [])]) {
      hear(said);
    }
  }
}

class Store implements Shared {
  all: Record<string, unknown> = {};
  readonly #ears: (() => void)[] = [];
  getAll() {
    return this.all;
  }
  set(name: string, value: unknown) {
    this.all = { ...this.all, [name]: value };
    for (const hear of this.#ears) {
      hear();
    }
    return Promise.resolve();
  }
  subscribe(_: string, hear: () => void) {
    this.#ears.push(hear);
  }
}

class StandInSelf extends Voice implements Own {
  id = 'peer_own';
  userId = 'user_own';
  name = 'Bea';
  presetName = 'openmind-guest';
  roomJoined = false;
  audioEnabled = false;
  videoEnabled = false;
  mediaPermissions: Record<'audio' | 'video', string> = { audio: 'ACCEPTED', video: 'ACCEPTED' };
  permissions = { canProduceVideo: 'CAN_REQUEST', kickParticipant: false };
  pinned = 0;
  readonly changes: unknown[] = [];
  #turn(kind: 'audio' | 'video', on: boolean) {
    if (kind === 'audio') {
      this.audioEnabled = on;
    } else {
      this.videoEnabled = on;
    }
    this.say(`${kind}Update`);
    return Promise.resolve();
  }
  enableAudio = () => this.#turn('audio', true);
  disableAudio = () => this.#turn('audio', false);
  enableVideo = () => this.#turn('video', true);
  disableVideo = () => this.#turn('video', false);
  pin() {
    this.pinned += 1;
    return Promise.resolve();
  }
  addVideoMiddleware(change: unknown) {
    this.changes.push(change);
    return Promise.resolve({ success: true });
  }
  removeVideoMiddleware(change: unknown) {
    this.changes.splice(this.changes.indexOf(change), 1);
    return Promise.resolve({ success: true });
  }
}

class StandInStage extends Voice implements Stage {
  status = 'OFF_STAGE';
  requests: { peerId: string; userId: string }[] = [];
  readonly granted: (readonly string[])[] = [];
  cancelled = 0;
  /** Whether the page of the host answers at once. */
  answers = true;
  become(status: string) {
    this.status = status;
    this.say('stageStatusUpdate', status);
    return Promise.resolve();
  }
  getAccessRequests() {
    return Promise.resolve({ stageRequests: this.requests });
  }
  grantAccess(userIds: readonly string[]) {
    this.granted.push(userIds);
    return Promise.resolve();
  }
  requestAccess() {
    return this.become(this.answers ? 'ACCEPTED_TO_JOIN_STAGE' : 'REQUESTED_TO_JOIN_STAGE');
  }
  cancelRequestAccess() {
    this.cancelled += 1;
    return this.become('OFF_STAGE');
  }
  join() {
    return this.become('ON_STAGE');
  }
  leave() {
    return this.become('OFF_STAGE');
  }
}

/** A room that does what the test says, in place of the one of Cloudflare. */
export class StandInMeeting implements Meeting {
  readonly self = new StandInSelf();
  readonly stage = new StandInStage();
  readonly others: Someone[] = [];
  readonly joined = Object.assign(new Voice(), { toArray: () => this.others });
  readonly participants = { joined: this.joined };
  readonly shared = new Map<string, Store>();
  readonly stores = {
    create: (name: string) => {
      const store = this.shared.get(name) ?? new Store();
      this.shared.set(name, store);
      return Promise.resolve(store);
    },
  };
  readonly chat = Object.assign(new Voice(), {
    pin: () => Promise.resolve('pinned'),
    unpin: () => Promise.resolve('unpinned'),
    fetchPinnedMessages: (): Promise<readonly unknown[]> => Promise.resolve([]),
  });
  readonly ai = new Voice();
  join() {
    this.self.roomJoined = true;
    this.self.say('roomJoined');
    return Promise.resolve();
  }
  leave() {
    return this.out('left');
  }
  out(state: string) {
    this.self.roomJoined = false;
    this.self.say('roomLeft', { state });
    return Promise.resolve();
  }
  comes(person: Someone) {
    this.others.push(person);
    this.joined.say('participantJoined', person);
  }
}

/** Shows the names of what stands in a layout, and makes our own elements as the kit does. */
class StandInRoom extends HTMLElement {
  config: { root: Record<string, unknown> } = { root: {} };
  iconPack = { warning: '!', mic_on: 'on', mic_off: 'off' };
  set meeting(_: Meeting) {
    const names = [
      'div#header-right',
      'rtk-meeting[meeting=joined]',
      'div#controlbar-center',
    ].flatMap((place) => this.config.root[place] ?? []);
    for (const name of names) {
      if (typeof name === 'string' && name.startsWith('om-')) {
        this.append(document.createElement(name));
      }
    }
  }
}

class StandInButton extends HTMLElement {
  isLoading = false;
  showWarning = false;
  #label = '';
  get label() {
    return this.#label;
  }
  set label(next: string) {
    this.#label = next;
    this.setAttribute('aria-label', next);
    this.setAttribute('role', 'button');
  }
}

/** The files of the kit, and what was asked of them. */
export function standInKit(meeting: StandInMeeting) {
  if (customElements.get('rtk-meeting') === undefined) {
    customElements.define('rtk-meeting', StandInRoom);
    customElements.define('rtk-controlbar-button', StandInButton);
  }
  const asked: Parameters<Kit['open']>[0][] = [];
  const kit: Kit = {
    open: (ask) => {
      asked.push(ask);
      return Promise.resolve(meeting);
    },
    layout: () => ({
      root: {
        'rtk-meeting[meeting=joined]': ['rtk-header', 'rtk-stage', 'rtk-controlbar'],
        'div#header-right': ['rtk-clock'],
        'div#controlbar-mobile': ['rtk-mic-toggle'],
      },
    }),
    words: (own) => (name) => own[name] ?? name,
  };
  const backdrop: Backdrop = {
    isSupported: () => true,
    init: () =>
      Promise.resolve({
        createStaticBackgroundVideoMiddleware: (picture) => Promise.resolve(picture),
        createBackgroundBlurVideoMiddleware: (strength) => Promise.resolve(`blur ${strength}`),
      }),
  };
  return {
    asked,
    loadKit: () => Promise.resolve(kit),
    loadBackdrop: () => Promise.resolve(backdrop),
  };
}
