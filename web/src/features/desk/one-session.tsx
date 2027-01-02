import { moneyText } from '../../domain/money.ts';
import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText, dayIn, dayText, isDay, momentOn, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { BookAtDesk } from '../../parts/book-at-desk.tsx';
import { useOffer } from '../../parts/company.ts';
import { WithFace } from '../../parts/face.tsx';
import { type AtDesk, FindAtDesk, FoundLine, FoundOne } from '../../parts/find-at-desk.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { NotesAt } from '../../parts/notes.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { CancelAtDesk } from '../../parts/person-now.tsx';
import { QuickSale } from '../../parts/quick-sale.tsx';
import { Shown } from '../../parts/shown.tsx';
import { OldAndNew, Step } from '../../parts/two-steps.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Row, Section, Stack } from '../../ui/page.tsx';
import { ChangeClass } from './change-class.tsx';

type Session = Schemas['OfficeSession'];
type Line = Schemas['RosterLine'];

interface About {
  readonly studio: Studio;
  readonly session: Session;
  /** They may do more than say who is there. */
  readonly worksDesk: boolean;
  /** Opens one of those who come. */
  readonly onPerson: (person: string) => void;
}

/** Who comes to one session. */
export function OneSession(about: About) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const { studio, session, worksDesk } = about;
  const looksUp = can(useMe(), 'people.view', studio.studio_id);
  const { day, time } = session.when;
  const { studio_id } = studio;
  const { session_id } = session;
  const isPrivate = session.appointment_option_id != null;
  const isOpen = session.state === 'open';
  const reading = useRead('/api/v1/desk/roster', { studio_id, session_id });
  const counts = (items: readonly Line[]) => {
    const here = items.filter(({ state }) => state === 'attended').length;
    const { booked, kept, plan } = session;
    return [texts.booked(booked - kept, plan.capacity + plan.online_capacity), texts.here(here)];
  };
  const items = reading.outcome?.type === 'ok' ? reading.outcome.value.items : [];
  const facts = [
    `${dayText(day, language)}, ${timeText(time, language)}`,
    ...(items.length === 0 ? [] : counts(items)),
  ];
  return (
    <Section
      title={nameOfOption(session.appointment_option_id) ?? nameOf(session.service_id)}
      beside={
        <>
          {session.client_place_id != null && <Address {...about} />}
          {worksDesk && looksUp && isOpen && !isPrivate && <BookSomeone {...about} />}
        </>
      }
    >
      <Note>{facts.join(' · ')}</Note>
      <Shown reading={reading}>
        {({ items, check_in_open }) =>
          items.length === 0 ? (
            <p>{texts.nobody}</p>
          ) : (
            <List>
              {items.map((line) => (
                <OnePerson
                  key={line.booking_id}
                  {...about}
                  line={line}
                  canCheckIn={check_in_open}
                />
              ))}
            </List>
          )
        }
      </Shown>
    </Section>
  );
}

interface Row1 extends About {
  readonly line: Line;
  readonly canCheckIn: boolean;
}

function OnePerson(row: Row1) {
  const messages = useMessages();
  const texts = messages.deskPage;
  const language = useLanguage();
  const { line, studio } = row;
  const facts = [
    texts.states[line.state],
    line.by_themselves && texts.bySelf,
    line.first_visit && texts.firstVisit,
    line.payment === 'open' &&
      (line.paid_from == null
        ? texts.toPay
        : texts.paidFrom(clockText(studio.time_zone, line.paid_from, language))),
    line.payment === 'bill' && texts.billed,
    line.payment === 'deposit' && texts.hasDeposit,
    line.fee != null &&
      texts.feeWaits(
        moneyText(line.fee.amount, line.fee.currency, language),
        clockText(studio.time_zone, line.fee.due_at, language),
      ),
    line.attendance === 'online' && messages.schedulePage.online,
  ];
  return (
    <Item actions={<Deeds {...row} />}>
      <WithFace name={line} photo={line.photo}>
        <Name {...row} />
        <Note>{facts.filter(Boolean).join(' · ')}</Note>
        {line.form_missing && <Note urgent>{texts.formMissing}</Note>}
      </WithFace>
      {line.notes.map((note, place) => (
        <p key={place}>{note}</p>
      ))}
    </Item>
  );
}

/** Opens who it is, for whoever may look people up. */
function Name({ studio, line, worksDesk, onPerson }: Row1) {
  const texts = useMessages().deskPage;
  const looksUp = can(useMe(), 'people.view', studio.studio_id);
  const name = fullName(line);
  return worksDesk && looksUp ? (
    <Button
      plain
      said={`${name}: ${texts.openThem}`}
      onPress={() => {
        onPerson(line.person_id);
      }}
    >
      {name}
    </Button>
  ) : (
    <strong>{name}</strong>
  );
}

function Deeds(row: Row1) {
  const { deskPage: texts, notesPage: notes } = useMessages();
  const { now } = usePlatform();
  const { studio, session, line, canCheckIn, worksDesk } = row;
  const input = { studio_id: studio.studio_id, booking_id: line.booking_id };
  const name = fullName(line);
  const { state } = line;
  return (
    <>
      {state === 'booked' && canCheckIn && (
        <ActButton path="/api/v1/desk/check-in" input={input} said={`${texts.checkIn}: ${name}`}>
          {texts.checkIn}
        </ActButton>
      )}
      {state === 'attended' && (
        <ActButton path="/api/v1/desk/undo-check-in" input={input} said={`${texts.undo}: ${name}`}>
          {texts.undo}
        </ActButton>
      )}
      {worksDesk && canPay(line) && (
        <QuickSale
          studio={studio.studio_id}
          person={line.person_id}
          name={name}
          visit={{
            booking_id: line.booking_id,
            service_id: session.service_id,
            appointment_option_id: session.appointment_option_id ?? null,
            isOfEarlier: session.when.day < dayIn(studio.time_zone, now()),
          }}
        />
      )}
      {!worksDesk && (
        <OpenForm label={notes.title} said={notes.about(name)} title={notes.about(name)} isShow>
          {(_, close) => (
            <Stack>
              <NotesAt studio={studio.studio_id} person={line.person_id} />
              <Row>{close}</Row>
            </Stack>
          )}
        </OpenForm>
      )}
      {worksDesk && (
        <OpenForm label={texts.more} said={`${texts.more}: ${name}`} title={name} isShow>
          {(close, cancel) => (
            <Stack>
              <More {...row} onDone={close} />
              <Row>{cancel}</Row>
            </Stack>
          )}
        </OpenForm>
      )}
    </>
  );
}

const IS_LOST = ['no_show', 'late_cancelled'] as const satisfies readonly Line['state'][];
const IS_OPEN = ['booked', 'waitlisted', 'offered'] as const satisfies readonly Line['state'][];
const isOne = (all: readonly Line['state'][], state: Line['state']) => all.includes(state);

/** Not after a late cancel: its bill is let go of, or paid. */
const canUsePass = ({ payment, state, paid_from }: Line): boolean =>
  payment === 'deposit' ||
  (payment === 'bill' && state !== 'late_cancelled') ||
  (payment === 'open' && paid_from == null);

/** They came, or will, and nothing was paid yet. */
const canPay = ({ payment, paid_from }: Line): boolean => payment === 'open' && paid_from == null;

const canChange = ({ state }: Line, { appointment_option_id }: Session): boolean =>
  state === 'booked' && appointment_option_id == null;

/** What is done less often. */
function More(row: Row1 & { onDone: () => void }) {
  const texts = useMessages().deskPage;
  const { studio, session, line, onDone } = row;
  const [isChanging, setIsChanging] = useState(false);
  const [cameBack, setCameBack] = useState(false);
  const to = (isOn: boolean) => () => {
    setIsChanging(isOn);
    setCameBack(!isOn);
  };
  if (!isChanging) {
    return (
      <Step key="more" title={texts.more} isNext={cameBack}>
        <Stack>
          <Rarer {...row} onChange={to(true)} />
        </Stack>
      </Step>
    );
  }
  const back = (
    <Button quiet onPress={to(false)}>
      {texts.toMore}
    </Button>
  );
  return (
    <Step key="change" title={texts.change}>
      <ChangeClass
        studio={studio}
        session={session}
        booking={line.booking_id}
        onDone={onDone}
        back={back}
      />
    </Step>
  );
}

function Rarer({
  studio,
  session,
  line,
  onDone,
  onChange,
}: Row1 & { onDone: () => void; onChange: () => void }) {
  const texts = useMessages().deskPage;
  const { studio_id } = studio;
  const { booking_id, state } = line;
  const hasBegun = usePlatform().now() >= new Date(session.when.starts_at);
  const isPrivate = session.appointment_option_id != null;
  const input = { studio_id, booking_id };
  return (
    <>
      <Link to="/clients/$person" params={{ person: line.person_id }}>
        {texts.openPerson}
      </Link>
      {canUsePass(line) && (
        <ActButton path="/api/v1/desk/use-pass" input={{ ...input, pass_id: null }} onDone={onDone}>
          {texts.usePass}
        </ActButton>
      )}
      {state === 'booked' && hasBegun && (
        <ActButton path="/api/v1/desk/no-show" input={input} onDone={onDone}>
          {texts.noShow}
        </ActButton>
      )}
      {isOne(IS_LOST, state) && (
        <ActButton path="/api/v1/desk/forgive" input={input} onDone={onDone}>
          {texts.forgive}
        </ActButton>
      )}
      {state === 'booked' && isPrivate && (
        <Move studio={studio} session={session} booking={booking_id} onDone={onDone} />
      )}
      {canChange(line, session) && !hasBegun && (
        <Button quiet onPress={onChange}>
          {texts.change}
        </Button>
      )}
      {isOne(IS_OPEN, state) && (
        <CancelAtDesk studio={studio_id} booking={booking_id} state={state} onDone={onDone} />
      )}
    </>
  );
}

function Move({
  studio,
  session,
  booking,
  onDone,
}: Pick<About, 'studio' | 'session'> & {
  booking: string;
  onDone: () => void;
}) {
  const texts = useMessages().deskPage;
  const { staff } = useStaff(studio.studio_id);
  const language = useLanguage();
  const { day, time } = session.when;
  const [to, setTo] = useState({ day, time });
  const said = (one: typeof to) => `${dayText(one.day, language)}, ${timeText(one.time, language)}`;
  const isNew = isDay(to.day) && to.time !== '' && (to.day !== day || to.time !== time);
  return (
    <ActForm
      path="/api/v1/appointments/move-for-client"
      submit={texts.move}
      needs={() => ['day', 'time']}
      read={(typed) => ({
        studio_id: studio.studio_id,
        booking_id: booking,
        starts_at: momentOn(studio.time_zone, {
          day: typed.text('day'),
          time: typed.text('time'),
        }),
        instructor_id: typed.maybe('instructor_id'),
      })}
      onDone={onDone}
    >
      <TextField
        name="day"
        type="date"
        label={texts.day}
        value={day}
        onType={(text) => {
          setTo((one) => ({ ...one, day: text }));
        }}
      />
      <TextField
        name="time"
        type="time"
        label={texts.time}
        value={time}
        onType={(text) => {
          setTo((one) => ({ ...one, time: text }));
        }}
      />
      <div role="status">{isNew && <OldAndNew old={said({ day, time })} next={said(to)} />}</div>
      <SelectField
        key={staff.length}
        name="instructor_id"
        label={texts.instructor}
        value={session.plan.instructor_id ?? ''}
        choices={staff.map((one) => [one.person_id, fullName(one)])}
      />
    </ActForm>
  );
}

/** Where the session is held, asked for only when it is needed. */
function Address({ studio, session }: Pick<About, 'studio' | 'session'>) {
  const texts = useMessages().deskPage;
  return (
    <OpenForm label={texts.address} isShow>
      {(_, cancel) => (
        <Stack>
          <WhereItIs studio={studio.studio_id} session={session.session_id} />
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function WhereItIs({ studio, session }: { studio: string; session: string }) {
  const reading = useRead('/api/v1/appointments/address', {
    studio_id: studio,
    session_id: session,
  });
  return (
    <Shown reading={reading}>
      {({ label, address }) => (
        <p>
          <strong>{label}</strong> {address}
        </p>
      )}
    </Shown>
  );
}

/** Finds someone, and books them with one press. */
function BookSomeone({ studio, session }: About) {
  const texts = useMessages().deskPage;
  const { studio_id } = studio;
  const [added, setAdded] = useState<string>();
  return (
    <OpenForm label={texts.book}>
      {(close, cancel) => {
        const deeds = (found: AtDesk) => (
          <BookAtDesk studio={studio_id} session={session} person={found.person} onDone={close} />
        );
        return (
          <Stack>
            <FindAtDesk
              studio={studio_id}
              label={texts.findPerson}
              isFirst
              deeds={deeds}
              onAdded={setAdded}
            >
              {added !== undefined && (
                <FoundOne studio={studio_id} person={added}>
                  {(found) => (
                    <List>
                      <FoundLine found={found}>{deeds(found)}</FoundLine>
                    </List>
                  )}
                </FoundOne>
              )}
            </FindAtDesk>
            <Row>{cancel}</Row>
          </Stack>
        );
      }}
    </OpenForm>
  );
}
