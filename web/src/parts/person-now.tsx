import { type ReactNode, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { inLanguage } from '../domain/copy.ts';
import { dayIn, dayText, later, timeText } from '../domain/days.ts';
import { fullName } from '../domain/names.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';
import { Tick } from '../ui/field.tsx';
import { Button, Item, List, Note, Row, Stack } from '../ui/page.tsx';
import { ActButton, ActForm, OpenForm } from './act.tsx';
import { BookAtDesk, useSessionText } from './book-at-desk.tsx';
import { useOffer, useOwnLanguage } from './company.ts';
import { LateAtDesk } from './fees.tsx';
import { type AtDesk, FoundOne } from './find-at-desk.tsx';
import { can, useMe } from './me.ts';
import { usePassText } from './passes.ts';
import { QuickSale } from './quick-sale.tsx';
import { ScanPaper } from './scan-paper.tsx';
import { Shown } from './shown.tsx';
import { useOfficeOptions } from './staff.ts';

type Studio = Pick<Schemas['StudioInfo'], 'studio_id' | 'time_zone'>;
type Session = Schemas['OfficeSession'];
type Booking = Schemas['BookingAtDesk'];

interface Now {
  readonly studio: Studio;
  readonly found: AtDesk;
}

/** How many classes of the day stand ready to book. The others are behind a button. */
const MOST_READY = 2;

/**
 * What the desk needs to know of one person, each fact with what can be done about it: the passes
 * they can use, what they have booked for the next week, and the forms they still have to sign.
 */
export function PersonNow({ studio, person }: { studio: Studio; person: string }) {
  return (
    <FoundOne studio={studio.studio_id} person={person}>
      {(found) => <NowWith studio={studio} found={found} />}
    </FoundOne>
  );
}

function NowWith(now: Now) {
  const { studio, found } = now;
  const me = useMe();
  const [said, setSaid] = useState('');
  const mayBook = can(me, 'bookings.edit', studio.studio_id) && !found.person.archived;
  return (
    <>
      <List>
        <Passes {...now}>{mayBook && <AnyDay {...now} onDone={setSaid} />}</Passes>
        {found.bookings.map((booking) => (
          <OneBooking key={booking.visit.booking_id} {...now} booking={booking} />
        ))}
        <Forms {...now} />
        {mayBook && <ToBook {...now} onDone={setSaid} />}
      </List>
      <div role="status">{said}</div>
    </>
  );
}

function Passes({ studio, found: { person, passes }, children }: Now & { children: ReactNode }) {
  const texts = useMessages().deskPage;
  const textOf = usePassText();
  return (
    <Item
      actions={
        <>
          <QuickSale studio={studio.studio_id} person={person.person_id} name={fullName(person)} />
          {children}
        </>
      }
    >
      {passes.length === 0 ? texts.noPasses : null}
      {passes.map((pass) => (
        <p key={pass.pass_id}>{textOf(pass)}</p>
      ))}
    </Item>
  );
}

/** When and what, such as "9:30 AM Slow Flow". On another day, with the day. */
function useVisitText(studio: Studio): (visit: Schemas['Visit']) => string {
  const language = useLanguage();
  const { now } = usePlatform();
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const today = dayIn(studio.time_zone, now());
  return ({ when, service_id, appointment_option_id }) => {
    const what = nameOfOption(appointment_option_id) ?? nameOf(service_id);
    const day = when.day === today ? '' : `${dayText(when.day, language)}, `;
    return `${day}${timeText(when.time, language)} ${what}`;
  };
}

interface Booked extends Now {
  readonly booking: Booking;
}

const isToPay = ({ payment, paid_from }: Schemas['Visit']): boolean =>
  payment === 'open' && paid_from == null;
const IS_OPEN: readonly Schemas['BookingState'][] = ['booked', 'waitlisted', 'offered'];

function OneBooking(booked: Booked) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const { studio, booking } = booked;
  const { visit } = booking;
  const what = useVisitText(studio)(visit);
  const facts = [
    texts.states[visit.state],
    isToPay(visit) && texts.toPay,
    visit.payment === 'bill' && texts.billed,
    visit.payment === 'deposit' && texts.hasDeposit,
  ];
  return (
    <Item actions={can(me, 'bookings.edit', studio.studio_id) && <Deeds {...booked} what={what} />}>
      {what}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}

function Deeds({ studio: { studio_id }, found, booking, what }: Booked & { what: string }) {
  const texts = useMessages().deskPage;
  const { visit, check_in_open } = booking;
  const { booking_id, state } = visit;
  const input = { studio_id, booking_id };
  return (
    <>
      {state === 'booked' && check_in_open && (
        <ActButton path="/api/v1/desk/check-in" input={input} said={`${texts.checkIn}: ${what}`}>
          {texts.checkIn}
        </ActButton>
      )}
      {state === 'attended' && (
        <ActButton path="/api/v1/desk/undo-check-in" input={input} said={`${texts.undo}: ${what}`}>
          {texts.undo}
        </ActButton>
      )}
      {isToPay(visit) && (
        <QuickSale
          studio={studio_id}
          person={found.person.person_id}
          name={what}
          visit={visit}
          hasPass={found.passes.length > 0}
        />
      )}
      {IS_OPEN.includes(state) && (
        <OpenForm label={texts.cancel} said={`${texts.cancel}: ${what}`}>
          {(close, cancel) => (
            <Stack>
              <CancelAtDesk studio={studio_id} booking={booking_id} state={state} onDone={close} />
              <Row>{cancel}</Row>
            </Stack>
          )}
        </OpenForm>
      )}
    </>
  );
}

/** Ends a booking, and says first what that costs them. */
export function CancelAtDesk({
  studio,
  booking,
  state,
  onDone,
}: {
  studio: string;
  booking: string;
  state: Schemas['BookingState'];
  onDone: () => void;
}) {
  const texts = useMessages().deskPage;
  return (
    <ActForm
      path="/api/v1/desk/cancel"
      submit={texts.cancel}
      read={(typed) => ({
        studio_id: studio,
        booking_id: booking,
        forgive: typed.isOn('forgive'),
      })}
      onDone={onDone}
    >
      {state === 'booked' && <LateAtDesk studioId={studio} booking={booking} />}
      <Tick name="forgive" label={texts.forgiveToo} on={false} />
    </ActForm>
  );
}

function Forms({ studio: { studio_id }, found: { person, missing_forms, to_scan } }: Now) {
  const { deskPage: texts, scanPage: scan } = useMessages();
  const language = useLanguage();
  const own = useOwnLanguage();
  const me = useMe();
  const { person_id } = person;
  const mayEdit = can(me, 'bookings.edit', studio_id);
  return (
    <>
      {missing_forms.map(({ form_id, edition, title }) => {
        const name = inLanguage(title, language, own) ?? '';
        return (
          <Item
            key={form_id}
            actions={
              mayEdit && (
                <ScanPaper
                  studio={studio_id}
                  title={name}
                  paper={{ person_id, form_id, edition }}
                />
              )
            }
          >
            <Note urgent>{texts.toSign(name)}</Note>
          </Item>
        );
      })}
      {to_scan.map(({ form_answer_id, title }) => {
        const name = inLanguage(title, language, own) ?? '';
        return (
          <Item
            key={form_answer_id}
            actions={
              mayEdit && <ScanPaper studio={studio_id} title={name} paper={{ form_answer_id }} />
            }
          >
            {name}
            <Note>{scan.missing}</Note>
          </Item>
        );
      })}
    </>
  );
}

/** Classes that still can be booked, without those this person has booked. */
function useClasses(
  { studio, found }: Now,
  day: string,
): { readonly reading: ReturnType<typeof useDay>; readonly fits: (one: Session) => boolean } {
  const { now } = usePlatform();
  const has = new Set(found.bookings.map(({ visit }) => visit.session_id));
  return {
    reading: useDay(studio.studio_id, day),
    fits: (one) =>
      one.state === 'open' &&
      one.appointment_option_id == null &&
      new Date(one.when.ends_at) > now() &&
      !has.has(one.session_id),
  };
}

const useDay = (studio_id: string, day: string) =>
  useRead('/api/v1/schedule/office', { studio_id, from: day, to: day });

interface Books extends Now {
  readonly onDone: (said: string) => void;
}

/** The next classes of today, one press away. */
function ToBook(now: Books) {
  const { now: clock } = usePlatform();
  const { reading, fits } = useClasses(now, dayIn(now.studio.time_zone, clock()));
  const items = reading.outcome?.type === 'ok' ? reading.outcome.value.items.filter(fits) : [];
  return items
    .slice(0, MOST_READY)
    .map((session) => <OneClass key={session.session_id} {...now} session={session} />);
}

/** Every other class, on any day. */
function AnyDay({ onDone, ...now }: Books) {
  const texts = useMessages().deskPage;
  const { now: clock } = usePlatform();
  return (
    <OpenForm label={texts.chooseClass} isShow>
      {(close, cancel) => (
        <Stack>
          <AnyClass
            {...now}
            today={dayIn(now.studio.time_zone, clock())}
            onDone={(said) => {
              onDone(said);
              close();
            }}
          />
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function OneClass({ studio, found, session, onDone }: Books & { session: Session }) {
  const texts = useMessages().deskPage;
  const { booked, kept, plan } = session;
  return (
    <Item
      actions={
        <BookAtDesk
          studio={studio.studio_id}
          session={session}
          person={found.person}
          onDone={onDone}
        />
      }
    >
      {useSessionText()(session)}
      <Note>{texts.booked(booked - kept, plan.capacity + plan.online_capacity)}</Note>
    </Item>
  );
}

function AnyClass({ today, onDone, ...now }: Books & { today: string }) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const [day, setDay] = useState(today);
  const { reading, fits } = useClasses(now, day);
  const go = (days: number) => () => {
    setDay(later(day, days));
  };
  return (
    <>
      <Row>
        {day > today && (
          <Button quiet onPress={go(-1)}>
            {texts.dayBefore}
          </Button>
        )}
        <strong aria-live="polite">{dayText(day, language)}</strong>
        <Button quiet onPress={go(1)}>
          {texts.dayAfter}
        </Button>
      </Row>
      <Shown reading={reading}>
        {({ items }) => {
          const classes = items.filter(fits);
          return classes.length === 0 ? (
            <Note>{texts.nothing}</Note>
          ) : (
            <List>
              {classes.map((session) => (
                <OneClass key={session.session_id} {...now} session={session} onDone={onDone} />
              ))}
            </List>
          );
        }}
      </Shown>
    </>
  );
}
