import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { clockText, dayText, timeText } from '../domain/days.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { ActForm } from './act.tsx';
import { useOffer } from './company.ts';
import { type ReadYes, WithFees } from './fees.tsx';
import { SelectField } from './form.tsx';
import { type Entry, Known } from './known.tsx';
import { Shown } from './shown.tsx';
import { usePlatform } from '../platform/platform.ts';
import { Choices } from '../ui/field.tsx';
import { Button, Dialog, Note, Onward, Row, Stack } from '../ui/page.tsx';
import { ForWhom } from './for-whom.tsx';
import { useMe } from './me.ts';
import { PayForPlace } from './offers.tsx';
import { usePassText } from './passes.ts';

type Session = Schemas['PublicSession'];
type Options = Schemas['BookingOptions'];
type Attendance = Schemas['Attendance'];

/** One class, and how to get a place in it. */
export function BookDialog({
  studioId,
  session,
  timeZone,
  facts,
  entry,
  onClose,
}: {
  studioId: string;
  session: Session;
  timeZone: string;
  facts: readonly string[];
  entry: Entry;
  onClose: () => void;
}) {
  const messages = useMessages();
  const language = useLanguage();
  const { services, nameOf } = useOffer();
  const { day, time } = session.when;
  const service = services.find(({ service_id }) => service_id === session.service_id);
  return (
    <Dialog title={nameOf(session.service_id)} onClose={onClose}>
      <p>{[`${dayText(day, language)}, ${timeText(time, language)}`, ...facts].join(' · ')}</p>
      <Stack>
        <Known entry={entry} why={messages.bookingPage.signIn}>
          {(me) => (
            <ForWhom me={me}>
              {(person) => (
                <HowToAttend hasBoth={session.online && service?.delivery === 'hybrid'}>
                  {(attendance) => (
                    <Booking
                      key={`${person} ${attendance ?? ''}`}
                      studioId={studioId}
                      session={session}
                      person={person}
                      attendance={attendance}
                      timeZone={timeZone}
                    />
                  )}
                </HowToAttend>
              )}
            </ForWhom>
          )}
        </Known>
        <Row>
          <Button quiet onPress={onClose}>
            {messages.close}
          </Button>
        </Row>
      </Stack>
    </Dialog>
  );
}

function HowToAttend({
  hasBoth,
  children,
}: {
  hasBoth: boolean;
  children: (attendance: Attendance | null) => ReactNode;
}) {
  const texts = useMessages().bookingPage;
  const [attendance, setAttendance] = useState<Attendance>('in_person');
  return hasBoth ? (
    <>
      <Choices
        kind="one"
        name="attendance"
        label={texts.how}
        chosen={[attendance]}
        choices={[
          ['in_person', texts.inPerson],
          ['online', texts.online],
        ]}
        onPick={(value) => {
          setAttendance(value === 'online' ? 'online' : 'in_person');
        }}
      />
      {children(attendance)}
    </>
  ) : (
    children(null)
  );
}

interface About {
  readonly studioId: string;
  readonly session: Session;
  readonly person: string;
  readonly attendance: Attendance | null;
  readonly timeZone: string;
}

function Booking(about: About) {
  const { session, person, attendance } = about;
  const reading = useRead('/api/v1/bookings/options', {
    session_id: session.session_id,
    person_id: person,
    attendance,
  });
  return <Shown reading={reading}>{(options) => <Outlook {...about} options={options} />}</Shown>;
}

function Outlook({ options, ...about }: About & { options: Options }) {
  const texts = useMessages().bookingPage;
  switch (options.outlook) {
    case 'uses_pass':
      return <WithPass {...about} options={options} />;
    case 'pay_at_desk':
      return (
        <Place {...about} options={options} submit={texts.book}>
          <p>{texts.payAtDesk}</p>
        </Place>
      );
    case 'can_wait':
      return (
        <Place {...about} options={options} submit={texts.wait} waits>
          <p>
            {texts.isFull} {options.waitlist_books ? texts.waitBooks : texts.waitAsks}
          </p>
        </Place>
      );
    case 'pay_now':
      return options.offers.length === 0 ? (
        <p>{texts.payFirst}</p>
      ) : (
        <Place {...about} options={options} submit={texts.keepPlace}>
          <p>{texts.keepWhilePaying}</p>
        </Place>
      );
    case 'booked':
      return <Booked {...about} options={options} />;
    case 'not_possible':
      return <NotPossible {...about} options={options} />;
  }
}

function WithPass({ options, ...about }: About & { options: Options }) {
  const texts = useMessages().bookingPage;
  const passText = usePassText();
  const usable = options.passes.filter(({ problem }) => problem == null).map(({ pass }) => pass);
  const [only] = usable;
  return (
    <Place {...about} options={options} submit={texts.book}>
      {usable.length > 1 ? (
        <SelectField
          name="pass_id"
          label={texts.whichPass}
          value={options.pass_id ?? undefined}
          choices={usable.map((pass) => [pass.pass_id, passText(pass)])}
        />
      ) : (
        only !== undefined && <p>{texts.usesPass(passText(only))}</p>
      )}
    </Place>
  );
}

type PlaceFacts = About & {
  options: Options;
  submit: string;
  waits?: boolean;
  children?: ReactNode;
};

/** The one button, and what it costs to change one's mind. */
function Place(facts: PlaceFacts) {
  const { studioId, person, options } = facts;
  // Whoever has yet to buy a pass may buy one without a limit.
  const hasNoLimit =
    options.outlook === 'pay_now' ||
    options.passes.some(({ pass, problem }) => problem == null && pass.left == null);
  return (
    <WithFees studioId={studioId} person={person} hasNoLimit={hasNoLimit}>
      {(fees, readYes) => <PlaceForm {...facts} fees={fees} readYes={readYes} />}
    </WithFees>
  );
}

function PlaceForm({
  session,
  person,
  attendance,
  timeZone,
  options,
  submit,
  waits = false,
  fees,
  readYes,
  children,
}: PlaceFacts & { fees: ReactNode; readYes: ReadYes }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const read = (typed: Typed) => ({
    session_id: session.session_id,
    person_id: person,
    attendance,
    pass_id: typed.maybe('pass_id'),
    wait: waits,
    agrees_to_fees: readYes(typed),
  });
  const { now } = usePlatform();
  const isFree = now() <= new Date(options.cancel_until);
  const until = clockText(timeZone, options.cancel_until, language);
  return (
    <ActForm path="/api/v1/bookings/create" submit={submit} read={read}>
      {children}
      <Note>
        {isFree ? texts.cancelUntil(until) : texts.neverFree}{' '}
        {options.late_cancel_costs_visit && (isFree ? texts.lateCosts : texts.costsNow)}
      </Note>
      {fees}
    </ActForm>
  );
}

function Booked({ options, ...about }: About & { options: Options }) {
  const texts = useMessages().bookingPage;
  const { state, booking_id, offers } = options;
  return (
    <>
      {state != null && <p role="status">{texts.states[state]}</p>}
      {state === 'offered' && <Place {...about} options={options} submit={texts.takePlace} />}
      {state === 'held' && booking_id != null && (
        <PayForPlace
          studioId={about.studioId}
          bookingId={booking_id}
          person={about.person}
          offers={offers}
        />
      )}
      <Onward>
        <Link to="/bookings">{texts.toBookings}</Link>
      </Onward>
    </>
  );
}

function NotPossible({ studioId, person, timeZone, options }: About & { options: Options }) {
  const texts = useMessages().bookingPage;
  const me = useMe();
  const language = useLanguage();
  const { opens_at, problem } = options;
  if (opens_at != null) {
    return <p>{texts.opensAt(clockText(timeZone, opens_at, language))}</p>;
  }
  const code = problem ?? 'not_open';
  // There, people buy only for themselves.
  const canBuy = options.offers.length > 0 && me?.person_id === person;
  return (
    <>
      <p>
        {explain({ type: 'problem', problem: { code, status: 409, reference: '' } }, language)}{' '}
        {code === 'no_usable_pass' && (canBuy ? texts.buyPass : texts.askForPass)}
      </p>
      {canBuy && (
        <Onward>
          <Link to="/prices" search={{ studio: studioId, only: options.offers.join(' ') }}>
            {texts.toPrices}
          </Link>
        </Onward>
      )}
    </>
  );
}
