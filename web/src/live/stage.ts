import { held, type Held, quietly } from './held.ts';
import { fieldOf, type MediaKind, type Meeting, textOf } from './kit.ts';

/** How long a guest waits for the page of the host to let them speak. */
const LONGEST_WAIT = 5_000;

const requestsIn = (said: unknown): { key: string; userId: string }[] =>
  (Array.isArray(said) ? said : []).flatMap((one: unknown) => {
    const userId = textOf(one, 'userId');
    return userId === '' ? [] : [{ key: textOf(one, 'peerId') || userId, userId }];
  });

/** With several hosts, only one of them answers, or the kit would be told twice. */
function anotherAnswers({ self, participants }: Meeting): boolean {
  const own = self.userId ?? '';
  return participants.joined
    .toArray()
    .some(
      ({ presetName, userId = '' }) =>
        presetName === self.presetName && own !== '' && userId !== '' && userId < own,
    );
}

/** The page of the host lets everyone on the stage who asks, each once. */
export function letAllSpeak(meeting: Meeting): void {
  const { self, stage, participants } = meeting;
  /** Who was let on, and with which answer. */
  let given = new Map<string, symbol>();
  const answer = (said: unknown) => {
    if (anotherAnswers(meeting)) {
      return;
    }
    const asked = requestsIn(said);
    const turn = Symbol('one answer');
    const fresh = asked.filter(({ key }) => !given.has(key));
    // Whoever does not ask any more can ask again later.
    given = new Map(asked.map(({ key }) => [key, given.get(key) ?? turn]));
    if (fresh.length > 0) {
      stage.grantAccess(fresh.map(({ userId }) => userId)).catch(() => {
        for (const { key } of fresh.filter((one) => given.get(one.key) === turn)) {
          given.delete(key);
        }
      });
    }
  };
  const ask = () => {
    if (self.roomJoined) {
      quietly(async () => {
        answer(fieldOf(await stage.getAccessRequests(), 'stageRequests'));
      });
    }
  };
  stage.on('stageAccessRequestUpdate', answer);
  self.on('roomJoined', ask);
  participants.joined.on('participantLeft', ask);
  participants.joined.on('stageStatusUpdate', (person) => {
    if (textOf(person, 'stageStatus') === 'OFF_STAGE') {
      given.delete(textOf(person, 'id'));
      given.delete(textOf(person, 'userId'));
    }
  });
  ask();
}

export interface Device {
  readonly isOn: boolean;
  readonly isBusy: boolean;
  /** `blocked`: the browser or the device does not let us. */
  readonly fault: 'failed' | 'blocked' | null;
}

export interface Devices {
  readonly microphone: Held<Device>;
  readonly camera: Held<Device>;
  press(kind: MediaKind): void;
}

const isBlocked = ({ self }: Meeting, kind: MediaKind): boolean =>
  ['DENIED', 'SYSTEM_DENIED'].includes(self.mediaPermissions?.[kind] ?? '');

const isOn = ({ self }: Meeting, kind: MediaKind): boolean =>
  kind === 'audio' ? self.audioEnabled : self.videoEnabled;

const turn = ({ self }: Meeting, kind: MediaKind, on: boolean): Promise<unknown> => {
  if (kind === 'audio') {
    return on ? self.enableAudio() : self.disableAudio();
  }
  return on ? self.enableVideo() : self.disableVideo();
};

/**
 * Only someone with a microphone or a camera on stands on the stage, and nobody off it is heard or
 * seen. So the one follows the other.
 */
async function tidy(meeting: Meeting): Promise<void> {
  const { self, stage } = meeting;
  if (stage.status === 'ON_STAGE' && !self.audioEnabled && !self.videoEnabled) {
    await stage.leave();
  }
  if (stage.status === 'OFF_STAGE') {
    if (self.audioEnabled) {
      await self.disableAudio();
    }
    if (self.videoEnabled) {
      await self.disableVideo();
    }
  }
}

const mayJoin = ({ stage }: Meeting): boolean =>
  stage.status === 'ACCEPTED_TO_JOIN_STAGE' || stage.status === 'ON_STAGE';

/** Waits until the stage is open for us. */
function heardYes(meeting: Meeting): { readonly yes: Promise<void>; readonly stop: () => void } {
  const { stage } = meeting;
  let stop: () => void = () => undefined;
  const yes = new Promise<void>((resolve, reject) => {
    const look = () => {
      if (mayJoin(meeting)) {
        resolve();
      }
    };
    const timer = setTimeout(() => {
      look();
      reject(new Error('Nobody answered'));
    }, LONGEST_WAIT);
    stage.on('stageStatusUpdate', look);
    stop = () => {
      clearTimeout(timer);
      stage.removeListener('stageStatusUpdate', look);
    };
  });
  return { yes, stop };
}

/** Asks for the stage, and waits for the yes. */
async function letOn(meeting: Meeting): Promise<void> {
  const { stage } = meeting;
  if (mayJoin(meeting)) {
    return;
  }
  const { yes, stop } = heardYes(meeting);
  try {
    if (stage.status !== 'REQUESTED_TO_JOIN_STAGE') {
      await stage.requestAccess();
    }
    if (!mayJoin(meeting)) {
      await yes;
    }
  } catch (fault) {
    quietly(() => stage.cancelRequestAccess());
    throw fault;
  } finally {
    stop();
  }
}

async function turnOn(meeting: Meeting, kind: MediaKind): Promise<void> {
  if (meeting.stage.status !== 'ON_STAGE') {
    await letOn(meeting);
    await meeting.stage.join();
  }
  await turn(meeting, kind, true);
  if (!isOn(meeting, kind)) {
    throw new Error('The browser did not turn it on');
  }
}

/** The microphone and the camera of a guest. All steps on the stage happen one after another. */
export function devicesOf(meeting: Meeting): Devices {
  const state = (kind: MediaKind) =>
    held<Device>({ isOn: isOn(meeting, kind), isBusy: false, fault: null });
  const both = { audio: state('audio'), video: state('video') };
  let last: Promise<unknown> = Promise.resolve();
  const inTurn = (step: () => Promise<void>): Promise<void> => {
    const next = last.then(step, step);
    last = next.catch(() => undefined);
    return next;
  };
  const check = () => {
    quietly(() => inTurn(() => tidy(meeting)));
  };
  const heard = (kind: MediaKind) => () => {
    const own = both[kind];
    own.tell({ ...own.now(), isOn: isOn(meeting, kind), fault: null });
    check();
  };
  meeting.self.on('audioUpdate', heard('audio'));
  meeting.self.on('videoUpdate', heard('video'));
  meeting.stage.on('stageStatusUpdate', check);

  const change = async (kind: MediaKind, on: boolean): Promise<Device['fault']> => {
    try {
      await inTurn(async () => {
        try {
          await (on ? turnOn(meeting, kind) : turn(meeting, kind, false));
        } finally {
          await tidy(meeting);
        }
      });
      return null;
    } catch {
      return isBlocked(meeting, kind) ? 'blocked' : 'failed';
    }
  };
  return {
    microphone: both.audio,
    camera: both.video,
    press: (kind) => {
      const own = both[kind];
      if (own.now().isBusy) {
        return;
      }
      const on = !isOn(meeting, kind);
      if (on && isBlocked(meeting, kind)) {
        own.tell({ isOn: false, isBusy: false, fault: 'blocked' });
        return;
      }
      own.tell({ isOn: !on, isBusy: true, fault: null });
      void change(kind, on).then((fault) => {
        own.tell({ isOn: isOn(meeting, kind), isBusy: false, fault });
      });
    },
  };
}
