import { Link } from '@tanstack/react-router';
import { type RefObject, useEffect, useRef } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { useClock } from '../../parts/clock.ts';
import { Failed } from '../../parts/form.tsx';
import { type Entry, Known } from '../../parts/known.tsx';
import { useOptionNames } from '../../parts/option-names.ts';
import { Shown } from '../../parts/shown.tsx';
import { Badge, Button, Item, List, Note, Onward, Page, Section } from '../../ui/page.tsx';

type Arriving = Schemas['ArrivingFor'];

/** How often it is looked again whether the time to check in has come. */
const LOOK = 30 * 1_000;

/** Where the tag and the code at the desk lead: a client says that they are there. */
export function HerePage({ studio, entry }: { studio: string | undefined; entry: Entry }) {
  const texts = useMessages().herePage;
  return (
    <Page title={texts.title}>
      {studio === undefined ? (
        <p>{texts.noStudio}</p>
      ) : (
        <Known entry={entry} why={texts.signIn}>
          {() => <Arrival studioId={studio} />}
        </Known>
      )}
    </Page>
  );
}

function Arrival({ studioId }: { studioId: string }) {
  const texts = useMessages().herePage;
  const reading = useRead('/api/v1/me/arrival', { studio_id: studioId });
  const { outcome, again } = reading;
  const isWaiting =
    outcome?.type === 'ok' &&
    outcome.value.items.some(({ step }) => step === 'early' || step === 'open');
  useEffect(() => {
    if (!isWaiting) {
      return;
    }
    const timer = setInterval(again, LOOK);
    return () => {
      clearInterval(timer);
    };
  }, [isWaiting, again]);
  return (
    <Shown reading={reading}>
      {({ studio_name, is_on, items }) => (
        <Section title={studio_name}>
          {items.length > 0 ? (
            <List>
              {items.map((one) => (
                <One key={one.booking_id} one={one} again={again} />
              ))}
            </List>
          ) : (
            <>
              <p>{is_on ? texts.nothing : texts.isOff}</p>
              <Onward>
                <Link to="/bookings">{texts.toBookings}</Link>
              </Onward>
            </>
          )}
        </Section>
      )}
    </Shown>
  );
}

/** Moves the focus to the status line after this item's own press, if the focus was lost. */
function useFocusAfterPress(
  step: string,
  placeRef: RefObject<HTMLDivElement | null>,
  pressedRef: RefObject<boolean>,
): void {
  useEffect(() => {
    if (!pressedRef.current) {
      return;
    }
    pressedRef.current = false;
    const active = document.activeElement;
    if (step === 'here' && (active === null || active === document.body)) {
      placeRef.current?.focus();
    }
  }, [step, placeRef, pressedRef]);
}

function One({ one, again }: { one: Arriving; again: () => void }) {
  const texts = useMessages().herePage;
  const { timeIn, momentIn } = useClock();
  const what = `${timeIn(one.time_zone, one.when.time)} ${useOptionNames()(one)}`;
  const { act, busy, failure } = useAct('/api/v1/bookings/check-in');
  const { step, booking_id, given_name } = one;
  const placeRef = useRef<HTMLDivElement>(null);
  const pressedRef = useRef(false);
  useFocusAfterPress(step, placeRef, pressedRef);
  return (
    <Item
      actions={
        step === 'open' && (
          <Button
            busy={busy}
            said={`${texts.checkIn}: ${given_name}, ${what}`}
            onPress={() => {
              pressedRef.current = true;
              void act({ booking_id }).then((outcome) => {
                if (outcome.type !== 'ok') {
                  pressedRef.current = false;
                  again();
                }
              });
            }}
          >
            {texts.checkIn}
          </Button>
        )
      }
    >
      <strong>{given_name}</strong>
      <div>{what}</div>
      <div ref={placeRef} role="status" tabIndex={-1}>
        {step === 'here' && <Badge look="good">{texts.isHere}</Badge>}
      </div>
      {step === 'early' && <Note>{texts.early(momentIn(one.time_zone, one.opens_at))}</Note>}
      {step === 'late' && <Note>{texts.late}</Note>}
      {one.to_pay && <Note>{texts.toPay}</Note>}
      {one.form_missing && (
        <Note>
          {texts.formMissing} <Link to="/bookings">{texts.toForms}</Link>
        </Note>
      )}
      {step === 'open' && <Failed failure={failure} />}
    </Item>
  );
}
