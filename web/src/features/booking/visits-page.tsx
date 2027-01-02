import { LateCancel } from '../../parts/fees.tsx';
import { useLateTexts } from '../../parts/late.ts';
import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { useClock } from '../../parts/clock.ts';
import { type Entry, Known } from '../../parts/known.tsx';
import { PayForPlace, PayWhatIsDue } from '../../parts/offers.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Page, Section } from '../../ui/page.tsx';
import { ForWhom } from '../../parts/for-whom.tsx';
import { FormsOf } from './forms.tsx';
import { ChangeIt } from './change-it.tsx';
import { MoveIt } from './move-it.tsx';
import { useOptionNames } from '../../parts/option-names.ts';
import { usePassText } from '../../parts/passes.ts';
import { RemindersOf } from './reminders.tsx';
import { RequestsOf } from './requests.tsx';
import { StandingOf } from './standing.tsx';
import { useInstructors } from '../../parts/instructors.ts';

type Visit = Schemas['Visit'];

/** All that someone has booked, and what they can still do about it. */
export function VisitsPage({ entry }: { entry: Entry }) {
  const texts = useMessages().bookingPage;
  return (
    <Page title={texts.title}>
      <Known entry={entry} why={texts.signInToSee}>
        {(me) => (
          <ForWhom me={me}>
            {(person) => (
              <div key={person}>
                <FormsOf person={person} />
                <RequestsOf person={person} />
                <VisitsOf person={person} />
                <StandingOf person={person} />
                <PassesOf person={person} />
                <RemindersOf person={person} />
              </div>
            )}
          </ForWhom>
        )}
      </Known>
    </Page>
  );
}

function VisitsOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  return (
    <Shown reading={useRead('/api/v1/me/bookings', { person_id: person })}>
      {({ coming, past }) => (
        <>
          <Section title={texts.coming}>
            <List>
              {coming.map((visit) => (
                <Coming key={visit.booking_id} visit={visit} person={person} />
              ))}
            </List>
            {coming.length === 0 && (
              <p>
                {texts.nothingComing} <Link to="/">{texts.toSchedule}</Link>
              </p>
            )}
          </Section>
          {past.length > 0 && (
            <Section title={texts.past}>
              <List>
                {past.map((visit) => (
                  <Item key={visit.booking_id}>
                    <About visit={visit} />
                  </Item>
                ))}
              </List>
            </Section>
          )}
        </>
      )}
    </Shown>
  );
}

/** Only what there is still to pay. */
function paymentText(
  { payment, paid_from }: Visit,
  { toPay, billed, hasDeposit }: Messages['bookingPage'],
): string {
  switch (payment) {
    case 'open':
      return paid_from == null ? toPay : '';
    case 'bill':
      return billed;
    case 'deposit':
      return hasDeposit;
    case 'pass':
    case 'order':
    case 'not_needed':
      return '';
  }
}

function About({ visit }: { visit: Visit }) {
  const texts = useMessages().bookingPage;
  const { momentIn } = useClock();
  const nameOf = useOptionNames();
  const instructor = useInstructors()(visit.instructor_id);
  const { cost } = useLateTexts();
  const { state, kept_until, paid_from, time_zone, late } = visit;
  const facts = [
    visit.session_cancelled ? texts.offByStudio : texts.states[state],
    instructor && texts.withName(instructor),
    visit.attendance === 'online' && texts.online,
    paymentText(visit, texts),
    late != null && cost(late, time_zone),
  ];
  return (
    <>
      <strong>{nameOf(visit)}</strong>
      <div>{momentIn(time_zone, visit.when.starts_at)}</div>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
      {paid_from != null && <Note>{texts.paidFrom(momentIn(time_zone, paid_from))}</Note>}
      {kept_until != null && (state === 'offered' || state === 'held') && (
        <Note>{texts.keptUntil(momentIn(time_zone, kept_until))}</Note>
      )}
    </>
  );
}

/** Someone who is checked in already has nothing to cancel, nor has who did cancel. */
const CAN_CANCEL: readonly Visit['state'][] = ['booked', 'held', 'waitlisted', 'offered'];

function Coming({ visit, person }: { visit: Visit; person: string }) {
  const texts = useMessages().bookingPage;
  const { state, session_id, attendance } = visit;
  const isPrivate = visit.appointment_option_id != null;
  return (
    <Item
      actions={
        !visit.session_cancelled && (
          <>
            {state === 'offered' && (
              <ActButton
                path="/api/v1/bookings/create"
                input={{
                  session_id,
                  person_id: person,
                  attendance,
                  pass_id: null,
                  wait: false,
                  agrees_to_fees: null,
                }}
              >
                {texts.takePlace}
              </ActButton>
            )}
            {state === 'held' && isPrivate && (
              <PayWhatIsDue studioId={visit.studio_id} bookingId={visit.booking_id} />
            )}
            {state === 'held' && !isPrivate && (
              <OpenForm label={texts.payNow} title={texts.payNow} isShow>
                {(_, close) => (
                  <>
                    <PayFor visit={visit} person={person} />
                    {close}
                  </>
                )}
              </OpenForm>
            )}
            {visit.can_move && <MoveIt visit={visit} />}
            {visit.can_change && <ChangeIt visit={visit} person={person} />}
            {CAN_CANCEL.includes(state) && <Cancel visit={visit} person={person} />}
          </>
        )
      }
    >
      <About visit={visit} />
    </Item>
  );
}

/** For who began to pay and came back later. */
function PayFor({ visit, person }: { visit: Visit; person: string }) {
  const { session_id, attendance } = visit;
  const reading = useRead('/api/v1/bookings/options', {
    session_id,
    person_id: person,
    attendance,
  });
  return (
    <Shown reading={reading}>
      {({ offers }) => (
        <PayForPlace
          studioId={visit.studio_id}
          bookingId={visit.booking_id}
          person={person}
          offers={offers}
        />
      )}
    </Shown>
  );
}

function Cancel({ visit, person }: { visit: Visit; person: string }) {
  const messages = useMessages();
  const texts = messages.bookingPage;
  const nameOf = useOptionNames();
  const { now } = usePlatform();
  const { momentIn } = useClock();
  const { booking_id, state } = visit;
  const label =
    state === 'waitlisted' ? texts.leaveLine : state === 'offered' ? texts.sayNo : texts.cancelIt;
  const isFree = now() <= new Date(visit.cancel_until);
  return (
    <OpenForm label={label} said={`${label}: ${nameOf(visit)}`} title={nameOf(visit)}>
      {(close) => (
        <ActForm
          path="/api/v1/bookings/cancel"
          submit={label}
          read={() => ({ booking_id })}
          onDone={close}
          more={
            <Button quiet onPress={close}>
              {messages.close}
            </Button>
          }
        >
          {state === 'booked' &&
            (isFree ? (
              <p>{texts.freeNow(momentIn(visit.time_zone, visit.cancel_until))}</p>
            ) : (
              <LateCancel studioId={visit.studio_id} person={person} booking={booking_id} />
            ))}
        </ActForm>
      )}
    </OpenForm>
  );
}

function PassesOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  const passText = usePassText();
  return (
    <Section title={texts.passes}>
      <Shown reading={useRead('/api/v1/me/passes', { person_id: person })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noPasses}</p>
          ) : (
            <List>
              {items.map((pass) => (
                <Item key={pass.pass_id}>
                  {passText(pass)}
                  {pass.state !== 'active' && <Note>{texts.passStates[pass.state]}</Note>}
                </Item>
              ))}
            </List>
          )
        }
      </Shown>
    </Section>
  );
}
