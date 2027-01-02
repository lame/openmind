import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import type { Cents } from '../../domain/cents.ts';
import { dayText, momentOn, timeText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { AppLanguage, Messages } from '../../i18n/messages.ts';
import { ActForm } from '../../parts/act.tsx';
import { WithFees } from '../../parts/fees.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { PayWhatIsDue } from '../../parts/offers.tsx';
import { useInstructors } from '../../parts/instructors.ts';
import { type Entry, Known } from '../../parts/known.tsx';
import { Button, Dialog, Note, Onward, Row, Stack } from '../../ui/page.tsx';
import type { FreeTime } from './free-times.tsx';
import { type Option, useOptionNames } from '../../parts/option-names.ts';

interface About {
  readonly option: Option;
  readonly studio: Schemas['StudioInfo'];
  readonly instructor: string | null;
  readonly place: string | null;
  /** `null` for a visitor, who signs in here. It is for themselves then. */
  readonly person: string | null;
  readonly entry: Entry;
  readonly onClose: () => void;
}

/** One free time, to book or to ask for. */
export function TimeDialog({ time, ...about }: About & { time: FreeTime }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const instructor = useInstructors()(time.instructor_id ?? about.instructor);
  const { day, time: at, starts_at } = time.when;
  const isAsked = time.way === 'ask_first';
  return (
    <Asked {...about} title={isAsked ? texts.askTitle : undefined}>
      {(person, onDone) => (
        <>
          <p>
            {dayText(day, language)}, {timeText(at, language)}
            {/* With anyone, someone else may be free by the time it is booked. */}
            {about.instructor !== null && instructor && ` · ${texts.withName(instructor)}`}
          </p>
          {isAsked ? (
            <Ask
              {...about}
              person={person}
              submit={texts.askThis}
              onDone={onDone}
              times={[starts_at]}
            />
          ) : (
            <Book {...about} person={person} startsAt={starts_at} onDone={onDone} />
          )}
        </>
      )}
    </Asked>
  );
}

/** Asks for a time that is not in the list. */
export function AskDialog(about: About) {
  const texts = useMessages().bookingPage;
  return (
    <Asked {...about} title={texts.askTitle}>
      {(person, onDone) => <Ask {...about} person={person} submit={texts.send} onDone={onDone} />}
    </Asked>
  );
}

type Done = 'booked' | 'asked' | { readonly toPay: string };

/** What both have around them: who asks, and what came of it. */
function Asked({
  option,
  studio,
  person,
  entry,
  title,
  onClose,
  children,
}: About & {
  title: string | undefined;
  children: (person: string, onDone: (done: Done) => void) => ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.bookingPage;
  const nameOf = useOptionNames();
  const [done, setDone] = useState<Done>();
  return (
    <Dialog title={title ?? nameOf(option)} onClose={onClose}>
      <Stack>
        {done === undefined ? (
          <Known entry={entry} why={texts.signIn}>
            {(me) => children(person ?? me.person_id, setDone)}
          </Known>
        ) : (
          <>
            <CameOf done={done} studioId={studio.studio_id} />
            <Onward>
              <Link to="/bookings">{texts.toBookings}</Link>
            </Onward>
          </>
        )}
        <Row>
          <Button quiet onPress={onClose}>
            {messages.close}
          </Button>
        </Row>
      </Stack>
    </Dialog>
  );
}

function CameOf({ done, studioId }: { done: Done; studioId: string }) {
  const texts = useMessages().bookingPage;
  if (typeof done === 'object') {
    return (
      <>
        <p role="status">{texts.payToBook}</p>
        <Row>
          <PayWhatIsDue studioId={studioId} bookingId={done.toPay} />
        </Row>
      </>
    );
  }
  return <p role="status">{done === 'booked' ? texts.bookedNow : texts.asked}</p>;
}

interface Acting extends About {
  readonly person: string;
  readonly onDone: (done: Done) => void;
}

const wishOf = ({ option, studio, instructor, place, person }: Acting) => ({
  studio_id: studio.studio_id,
  appointment_option_id: option.appointment_option_id,
  instructor_id: instructor,
  person_id: person,
  client_place_id: place,
});

/** What it costs with whoever was chosen. `null` where nobody can pay for it here. */
function dueFor(
  { takes_cards, price, instructors }: Option,
  instructor: string | null,
): Cents | null {
  const own = instructors.find(({ instructor_id }) => instructor_id === instructor)?.own_price;
  return takes_cards ? (own ?? price ?? null) : null;
}

/** What happens at once, and what when there is no pass. */
function howPaid(
  { option: { paid, pay_days, deposit, currency, adds_tax }, option, instructor }: About,
  { bookingPage: texts, shopPage: { plusTax } }: Messages,
  language: AppLanguage,
): string {
  const amount = (owed: Cents) =>
    moneyText(owed, currency, language) + (adds_tax ? ` ${plusTax}` : '');
  const price = dueFor(option, instructor);
  switch (paid) {
    case 'deposit':
    case 'at_booking':
      if (price === null) {
        return texts.passOnly;
      }
      return deposit != null && deposit.amount < price
        ? texts.passOrDeposit(amount(deposit.amount))
        : texts.passOrPay(amount(price));
    case 'after':
      return texts.passOrAfter;
    case 'invoice':
      return texts.passOrInvoice(pay_days ?? 1);
  }
}

function Book({ startsAt, ...acting }: Acting & { startsAt: string }) {
  const messages = useMessages();
  const texts = messages.bookingPage;
  const language = useLanguage();
  const { option, studio, person, onDone } = acting;
  return (
    <WithFees
      studioId={studio.studio_id}
      person={person}
      hint={option.paid === 'deposit' ? texts.feeWithPass : ''}
    >
      {(fees, readYes) => (
        <ActForm
          path="/api/v1/appointments/book"
          submit={texts.book}
          read={(typed) => ({
            ...wishOf(acting),
            starts_at: startsAt,
            pass_id: null,
            agrees_to_fees: readYes(typed),
          })}
          onDone={({ state, booking_id }) => {
            onDone(state === 'held' ? { toPay: booking_id } : 'booked');
          }}
        >
          <p>
            {howPaid(acting, messages, language)} {option.uses > 1 && texts.usesVisits(option.uses)}
          </p>
          <Note>{texts.cancelLater}</Note>
          {fees}
        </ActForm>
      )}
    </WithFees>
  );
}

function Ask({
  times,
  submit,
  ...acting
}: Acting & {
  /** Without them, the form asks for one. */
  times?: readonly string[];
  submit: string;
}) {
  const texts = useMessages().bookingPage;
  const { studio, onDone } = acting;
  const zone = studio.time_zone;
  // A day without a time says nothing, and so does a time without a day.
  const half = (typed: Typed): string[] => {
    const names = ['day', 'time'];
    return names.some((name) => typed.text(name) !== '') ? names : [];
  };
  const typedTime = (typed: Typed): string[] => {
    const [day, time] = [typed.text('day'), typed.text('time')];
    return day === '' || time === '' ? [] : [momentOn(zone, { day, time })];
  };
  return (
    <ActForm
      path="/api/v1/appointments/requests/create"
      submit={submit}
      needs={half}
      marks={{ times: ['day', 'time'] }}
      read={(typed) => ({
        ...wishOf(acting),
        times: times ?? typedTime(typed),
        message: typed.text('message'),
      })}
      onDone={() => {
        onDone('asked');
      }}
    >
      {times === undefined && (
        <>
          <TextField name="day" type="date" label={texts.day} />
          <TextField name="time" type="time" label={texts.time} />
        </>
      )}
      <LongTextField name="message" label={texts.message} hint={texts.messageHint} />
      <Note>
        {texts.asksOnly} {texts.asksAgain}
      </Note>
    </ActForm>
  );
}
