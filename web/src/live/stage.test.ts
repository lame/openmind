// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { StandInMeeting } from '../testing/live-kit.ts';
import { devicesOf, letAllSpeak } from './stage.ts';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});
const settle = () => vi.advanceTimersByTimeAsync(0);

const host = () => {
  const meeting = new StandInMeeting();
  meeting.self.presetName = 'openmind-host';
  meeting.self.userId = 'host_2';
  letAllSpeak(meeting);
  return meeting;
};
const gus = { peerId: 'peer_gus', userId: 'gus' };

it('lets each one on the stage once, however often the kit says that they ask', async () => {
  const meeting = host();
  meeting.stage.say('stageAccessRequestUpdate', [gus]);
  meeting.stage.say('stageAccessRequestUpdate', [gus, { peerId: 'p2', userId: 'bea' }]);
  await settle();
  expect(meeting.stage.granted).toEqual([['gus'], ['bea']]);
});

it('lets someone on again who left the stage', async () => {
  const meeting = host();
  meeting.stage.say('stageAccessRequestUpdate', [gus]);
  meeting.joined.say('stageStatusUpdate', {
    id: 'peer_gus',
    userId: 'gus',
    stageStatus: 'OFF_STAGE',
  });
  meeting.stage.say('stageAccessRequestUpdate', [gus]);
  await settle();
  expect(meeting.stage.granted).toEqual([['gus'], ['gus']]);
});

it('tries again after the service said no', async () => {
  const meeting = host();
  const grant = vi.spyOn(meeting.stage, 'grantAccess').mockRejectedValueOnce(new Error('no'));
  meeting.stage.say('stageAccessRequestUpdate', [gus]);
  await settle();
  meeting.stage.say('stageAccessRequestUpdate', [gus]);
  await settle();
  expect(grant).toHaveBeenCalledTimes(2);
});

it('finds those who asked before the host came, and leaves the answer to one host', async () => {
  const meeting = host();
  meeting.stage.requests = [gus];
  await meeting.join();
  await settle();
  expect(meeting.stage.granted).toEqual([['gus']]);

  const second = host();
  second.comes({ id: 'p', userId: 'host_1', presetName: 'openmind-host' });
  second.stage.say('stageAccessRequestUpdate', [gus]);
  await settle();
  expect(second.stage.granted).toEqual([]);
  // The other one leaves without an answer.
  second.others.length = 0;
  second.stage.requests = [gus];
  second.self.roomJoined = true;
  second.joined.say('participantLeft');
  await settle();
  expect(second.stage.granted).toEqual([['gus']]);
});

it('brings a guest on the stage with the first device, and off it with the last', async () => {
  const meeting = new StandInMeeting();
  const { self, stage } = meeting;
  const devices = devicesOf(meeting);
  devices.press('audio');
  expect(devices.microphone.now()).toEqual({ isOn: false, isBusy: true, fault: null });
  await settle();
  expect(stage.status).toBe('ON_STAGE');
  expect(devices.microphone.now()).toEqual({ isOn: true, isBusy: false, fault: null });
  devices.press('video');
  await settle();
  devices.press('audio');
  await settle();
  expect(stage.status).toBe('ON_STAGE');
  devices.press('video');
  await settle();
  expect(stage.status).toBe('OFF_STAGE');
  expect(self.videoEnabled).toBe(false);
});

it('turns everything off when the host takes someone from the stage', async () => {
  const meeting = new StandInMeeting();
  const devices = devicesOf(meeting);
  devices.press('audio');
  await settle();
  await meeting.stage.become('OFF_STAGE');
  await settle();
  expect(meeting.self.audioEnabled).toBe(false);
  expect(devices.microphone.now().isOn).toBe(false);
});

it('gives up when no host answers, and takes the question back', async () => {
  const meeting = new StandInMeeting();
  meeting.stage.answers = false;
  const devices = devicesOf(meeting);
  devices.press('audio');
  await vi.advanceTimersByTimeAsync(5_000);
  expect(devices.microphone.now()).toEqual({ isOn: false, isBusy: false, fault: 'failed' });
  expect(meeting.stage.cancelled).toBe(1);
  expect(meeting.self.audioEnabled).toBe(false);
});

it('says when the browser does not let us', async () => {
  const meeting = new StandInMeeting();
  meeting.self.mediaPermissions.video = 'SYSTEM_DENIED';
  const devices = devicesOf(meeting);
  devices.press('video');
  await settle();
  expect(devices.camera.now().fault).toBe('blocked');
  expect(meeting.stage.status).toBe('OFF_STAGE');
});
