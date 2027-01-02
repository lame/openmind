import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useSendPhoto } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';
import { FileInput } from '../ui/field.tsx';
import { Alert, Button, Note, Row, Stack } from '../ui/page.tsx';
import { ActButton, OpenForm } from './act.tsx';
import style from './face.module.css';
import { type Named, WithFace } from './face.tsx';
import { Failed } from './form.tsx';

interface PhotoFacts {
  readonly personId: string;
  readonly name: Named;
  readonly photo?: string | null | undefined;
  /** The desk for a client, or someone for themselves and those they look after. */
  readonly by: 'desk' | 'self';
}

const REMOVE = { desk: '/api/v1/people/photo/remove', self: '/api/v1/me/photo/remove' } as const;

/** A photo of someone, and what changes it. */
export function PhotoOf({ children, ...of }: PhotoFacts & { children?: ReactNode }) {
  const texts = useMessages().photos;
  const { personId, name, photo, by } = of;
  const has = photo != null;
  const label = has ? texts.change : texts.add;
  return (
    <WithFace name={name} photo={photo} size="large">
      <Stack>
        {children}
        <Row>
          <OpenForm label={label} said={`${label}: ${fullName(name)}`}>
            {(close, cancel) => <TakePhoto {...of} onDone={close} cancel={cancel} />}
          </OpenForm>
          {has && (
            <ActButton
              path={REMOVE[by]}
              input={{ person_id: personId }}
              said={`${texts.remove}: ${fullName(name)}`}
            >
              {texts.remove}
            </ActButton>
          )}
          {has && by === 'self' && (
            <a href={photo} download="photo.jpg" aria-label={`${texts.save}: ${fullName(name)}`}>
              {texts.save}
            </a>
          )}
        </Row>
      </Stack>
    </WithFace>
  );
}

/** What the camera sees, as long as this is on the screen. */
function useCamera(facing: 'user' | 'environment') {
  const view = useRef<HTMLVideoElement>(null);
  const [works, setWorks] = useState<boolean>();
  const { camera } = usePlatform();
  useEffect(() => {
    const place = view.current;
    let isGone = false;
    let turnOff: (() => void) | null = null;
    if (place !== null) {
      void camera(place, facing).then((opened) => {
        turnOff = opened;
        if (isGone) {
          opened?.();
        } else {
          setWorks(opened !== null);
        }
      });
    }
    return () => {
      isGone = true;
      turnOff?.();
    };
  }, [camera, facing]);
  return { view, works };
}

function useIsOpen() {
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  return isOpen;
}

function TakePhoto({
  personId,
  by,
  onDone,
  cancel,
}: PhotoFacts & { onDone: () => void; cancel: ReactNode }) {
  const texts = useMessages().photos;
  const { portrait } = usePlatform();
  // At the desk the client stands on the other side of a tablet.
  const { view, works } = useCamera(by === 'desk' ? 'environment' : 'user');
  const { send, busy, failure } = useSendPhoto(by, personId);
  const [unread, setUnread] = useState(false);
  const isOpen = useIsOpen();
  // Two quick taps are one photo.
  const isKeeping = useRef(false);

  const keep = async (from: Blob | HTMLVideoElement) => {
    if (isKeeping.current) {
      return;
    }
    isKeeping.current = true;
    const photo = await portrait(from);
    // Whoever cancelled meanwhile wants none.
    if (isOpen.current) {
      setUnread(photo === null);
      if (photo !== null && (await send(photo))) {
        onDone();
      }
    }
    isKeeping.current = false;
  };
  return (
    <Stack>
      <Note>{texts.why[by]}</Note>
      {works === false ? (
        <Note>{texts.noCamera}</Note>
      ) : (
        <video ref={view} className={style['view']} aria-label={texts.view} muted playsInline />
      )}
      <FileInput
        name="photo"
        label={texts.file}
        accept="image/*"
        onPick={(file) => {
          if (file !== undefined) {
            void keep(file);
          }
        }}
      />
      {unread && <Alert>{texts.unread}</Alert>}
      <Failed failure={failure} />
      <Row>
        {works === true && (
          <Button
            busy={busy}
            onPress={() => {
              if (view.current !== null) {
                void keep(view.current);
              }
            }}
          >
            {texts.take}
          </Button>
        )}
        {cancel}
      </Row>
    </Stack>
  );
}
