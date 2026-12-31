import { createElement, useEffect, useState } from 'react';
import type { Held } from './held.ts';
import type { MediaKind } from './kit.ts';
import { type PartFacts, useHeld } from './part.ts';
import type { InRoom } from './room.ts';
import type { Device } from './stage.ts';

/** The hand of Lucide (ISC licence). The kit takes its pictures as text. */
const hand = (fill: string) =>
  `<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="${fill}" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M18 11V6a2 2 0 0 0-4 0"/><path d="M14 10V4a2 2 0 0 0-4 0v2"/><path d="M10 10.5V6a2 2 0 0 0-4 0v8"/><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"/></svg>`;

/** The kit shows it for some seconds, over whatever is open. */
export function tell(message: string, icon?: string): void {
  document.dispatchEvent(
    new CustomEvent('rtkNotification', {
      detail: { id: 'openmind', message, icon, duration: 8_000 },
    }),
  );
}

function BarButton({
  room,
  size,
  label,
  icon,
  isBusy = false,
  hasFault = false,
  isOff = false,
  onPress,
}: {
  room: InRoom;
  size: string | undefined;
  label: string;
  icon: string;
  isBusy?: boolean;
  hasFault?: boolean;
  isOff?: boolean;
  onPress: () => void;
}) {
  // The kit gives its elements their facts as properties. React does the same once they are known.
  return createElement('rtk-controlbar-button', {
    label,
    icon,
    iconPack: room.icons,
    isLoading: isBusy,
    showWarning: hasFault,
    size,
    class: isOff ? 'red-icon' : '',
    onClick: onPress,
  });
}

/** Shows the kit's own page on how to allow a microphone or a camera. */
const askPermission = (host: HTMLElement, kind: MediaKind) => {
  host.dispatchEvent(
    new CustomEvent('rtkStateUpdate', {
      bubbles: true,
      composed: true,
      detail: { activePermissionsMessage: { enabled: true, kind } },
    }),
  );
};

function DeviceToggle({
  facts: { room, host, size },
  kind,
  device,
  labels: [on, off],
  icons: [onIcon, offIcon],
}: {
  facts: PartFacts;
  kind: MediaKind;
  device: Held<Device>;
  labels: readonly [on: string, off: string];
  icons: readonly [on: string, off: string];
}) {
  const { isOn, isBusy, fault } = useHeld(device);
  const { failed } = room.texts;
  const warning = room.icons['warning'];
  useEffect(() => {
    if (fault === 'blocked') {
      askPermission(host, kind);
    }
    if (fault === 'failed') {
      tell(failed, warning);
    }
  }, [fault, host, kind, failed, warning]);
  return (
    <>
      <BarButton
        room={room}
        size={size}
        label={isOn ? on : off}
        icon={room.icons[isOn ? onIcon : offIcon] ?? ''}
        isBusy={isBusy}
        hasFault={fault !== null}
        isOff={!isOn}
        onPress={() => room.devices?.press(kind)}
      />
      <span role="status" className="unseen">
        {fault === 'failed' && failed}
      </span>
    </>
  );
}

export function MicrophoneToggle(facts: PartFacts) {
  const { devices, texts } = facts.room;
  return devices === undefined ? null : (
    <DeviceToggle
      facts={facts}
      kind="audio"
      device={devices.microphone}
      labels={[texts.micOn, texts.micOff]}
      icons={['mic_on', 'mic_off']}
    />
  );
}

export function CameraToggle(facts: PartFacts) {
  const { devices, texts } = facts.room;
  return devices === undefined ? null : (
    <DeviceToggle
      facts={facts}
      kind="video"
      device={devices.camera}
      labels={[texts.cameraOn, texts.cameraOff]}
      icons={['video_on', 'video_off']}
    />
  );
}

export function HandToggle({ room, size }: PartFacts) {
  const { hands, texts, icons } = room;
  const up = useHeld(hands.up);
  const [hasFailed, setHasFailed] = useState(false);
  const isUp = up.some(({ isOwn }) => isOwn);
  return (
    <>
      <BarButton
        room={room}
        size={size}
        label={isUp ? texts.handDown : texts.handUp}
        icon={hand(isUp ? 'currentColor' : 'none')}
        onPress={() => {
          setHasFailed(false);
          void hands.toggleOwn().then((worked) => {
            setHasFailed(!worked);
            if (!worked) {
              tell(texts.failed, icons['warning']);
            }
          });
        }}
      />
      <span role="status" className="unseen">
        {hasFailed && texts.failed}
      </span>
    </>
  );
}
