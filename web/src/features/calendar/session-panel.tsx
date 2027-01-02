import { Link } from '@tanstack/react-router';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayText, isDay, later } from '../../domain/days.ts';
import { spanText } from '../../domain/short-times.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { type Service, useOffer } from '../../parts/company.ts';
import { WithFace } from '../../parts/face.tsx';
import { TextField } from '../../parts/form.tsx';
import { can, type Me, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { PlanFields, RepeatFields, readPlan, readRepeats } from '../../parts/plan-fields.tsx';
import { BookSomeone, CheckIn } from '../../parts/roster.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Row, StepTo } from '../../ui/page.tsx';
import { type Leaving, SidePanel } from '../../ui/side-panel.tsx';
import { hasTyped } from '../../ui/typed-in.ts';
import { isSessionOver } from './box-facts.tsx';
import { type Session, byTime, shownSessions } from './columns.ts';
import { AskForSubstitute, Substitute } from './find-substitute.tsx';
import { useIsOwn } from './own.ts';
import { type CalendarPlace, teachersOf } from './place.ts';
import style from './session-panel.module.css';

type Series = Schemas['SeriesInfo'];
type Line = Schemas['RosterLine'];
type Doing = 'nothing' | 'substitute' | Deed;

interface About {
  readonly studio: Studio;
  readonly session: Session;
  readonly today: string;
}

export interface SessionPanelProps {
  readonly studio: Studio;
  readonly session: Session;
  readonly sessions: readonly Session[];
  readonly place: CalendarPlace;
  readonly today: string;
  readonly canEdit: boolean;
  readonly leaving: Leaving;
  readonly wasMoved: boolean;
  readonly isSaved: boolean;
  readonly onSaved: () => void;
  readonly onClearSaved: () => void;
  readonly onStep: (id: string) => void;
  readonly onClose: () => void;
  readonly onShowDay: (day: string) => void;
  readonly onMove?: (() => void) | undefined;
  readonly onCopy?: (() => void) | undefined;
}

const byWhen = (a: Session, b: Session): number =>
  a.when.day.localeCompare(b.when.day) || byTime(a, b);

/** One planned time in the panel beside the grid, with what can be done with it. */
export function SessionPanel(input: SessionPanelProps) {
  const {
    studio,
    session,
    sessions,
    place,
    canEdit,
    leaving,
    wasMoved,
    isSaved,
    onSaved,
    onClearSaved,
    onStep,
    onClose,
    onMove,
  } = input;
  const messages = useMessages();
  const texts = messages.calendarPage;
  const { services, nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const service = services.find(({ service_id }) => service_id === session.service_id);
  const title = nameOfOption(session.appointment_option_id) ?? nameOf(session.service_id);
  const ordered = [...shownSessions(sessions, teachersOf(place), place.room)].sort(byWhen);
  const at = ordered.findIndex(({ session_id }) => session_id === session.session_id);
  const before = at > 0 ? ordered[at - 1] : undefined;
  const after = at >= 0 ? ordered[at + 1] : undefined;
  const status = isSaved ? (
    messages.saved
  ) : wasMoved ? (
    <span key={session.session_id}>{title}</span>
  ) : null;
  const steps = (
    <>
      <StepTo
        to="before"
        said={texts.before}
        off={before === undefined}
        onPress={() => {
          if (before !== undefined) {
            onStep(before.session_id);
          }
        }}
      />
      <StepTo
        to="after"
        said={texts.after}
        off={after === undefined}
        onPress={() => {
          if (after !== undefined) {
            onStep(after.session_id);
          }
        }}
      />
    </>
  );
  return (
    <SidePanel
      title={title}
      steps={steps}
      closing={messages.close}
      onClose={onClose}
      leaving={leaving}
      status={status}
      isStatusShown={isSaved}
    >
      <SessionDetails
        key={session.session_id}
        studio={studio}
        session={session}
        service={service}
        today={input.today}
        canEdit={canEdit}
        onSaved={onSaved}
        onClearSaved={onClearSaved}
        onShowDay={input.onShowDay}
        onMove={onMove}
        onCopy={input.onCopy}
      />
    </SidePanel>
  );
}

/** What it is a part of, if it repeats. */
function useSeries({ studio, session }: Pick<About, 'studio' | 'session'>): Series | undefined {
  const { outcome } = useRead('/api/v1/series', { studio_id: studio.studio_id });
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  return all.find(({ series_id }) => series_id === session.series_id);
}

interface DetailsProps extends About {
  readonly service: Service | undefined;
  readonly canEdit: boolean;
  readonly onSaved: () => void;
  readonly onClearSaved: () => void;
  readonly onShowDay: (day: string) => void;
  readonly onMove?: (() => void) | undefined;
  readonly onCopy?: (() => void) | undefined;
}

function SessionDetails(input: DetailsProps) {
  const { studio, session, onSaved, onClearSaved } = input;
  const { now } = usePlatform();
  const [doing, setDoing] = useState<Doing>('nothing');
  const series = useSeries({ studio, session });
  const isOver = isSessionOver(session, now());
  const done = () => {
    setDoing('nothing');
    onSaved();
  };
  const startDoing = (doing: Doing) => {
    onClearSaved();
    setDoing(doing);
  };
  return (
    <DoingPart
      {...input}
      doing={doing}
      isOver={isOver}
      series={series}
      onDo={startDoing}
      onDone={done}
      onSaved={onSaved}
    />
  );
}

interface PartProps extends DetailsProps {
  readonly doing: Doing;
  readonly isOver: boolean;
  readonly series: Series | undefined;
  readonly onDo: (doing: Doing) => void;
  readonly onDone: () => void;
  readonly onSaved: () => void;
}

function DoingPart(input: PartProps) {
  const { studio, session, service, series } = input;
  const messages = useMessages();
  const { today, doing, isOver, onDo, onDone, onSaved, onShowDay } = input;
  const back = (
    <Button
      quiet
      onPress={() => {
        onDo('nothing');
      }}
    >
      {messages.schedulePage.goBack}
    </Button>
  );
  const shared = { studio, session, today, service, back, onDone };
  switch (doing) {
    case 'nothing':
      return (
        <Overview
          studio={studio}
          session={session}
          service={service}
          canEdit={input.canEdit}
          isOver={isOver}
          hasSeries={series !== undefined}
          onDo={onDo}
          onSaved={onSaved}
          onShowDay={onShowDay}
          onMove={input.onMove}
          onCopy={input.onCopy}
        />
      );
    case 'substitute':
      return <AskForSubstitute studioId={studio.studio_id} session={session} back={back} />;
    case 'change':
      return (
        <ChangeOne
          studio={studio}
          session={session}
          service={service}
          back={back}
          onSaved={onSaved}
          onShowDay={onShowDay}
        />
      );
    case 'cancel':
      return <CancelOne {...shared} />;
    case 'change-series':
      return series === undefined ? null : <ChangeSeries {...shared} series={series} />;
    case 'end-series':
      return series === undefined ? null : <EndSeries {...shared} series={series} />;
  }
}

interface OverviewProps extends Pick<About, 'studio' | 'session'> {
  readonly service: Service | undefined;
  readonly canEdit: boolean;
  readonly isOver: boolean;
  readonly hasSeries: boolean;
  readonly onDo: (doing: Doing) => void;
  readonly onSaved: () => void;
  readonly onShowDay: (day: string) => void;
  readonly onMove?: (() => void) | undefined;
  readonly onCopy?: (() => void) | undefined;
}

const TEXT_OF = {
  change: 'changeOne',
  cancel: 'cancelOne',
  'change-series': 'changeSeries',
  'end-series': 'endSeries',
} as const;

type Deed = keyof typeof TEXT_OF;

function whatCanBeDone(
  state: Session['state'],
  hasSeries: boolean,
  isOver: boolean,
): readonly Deed[] {
  const isComing = state === 'draft' || state === 'open';
  return [
    ...(isComing && isOver ? (['change'] as const) : []),
    ...(isComing ? (['cancel'] as const) : []),
    ...(hasSeries ? (['change-series', 'end-series'] as const) : []),
  ];
}

function overviewOf(input: {
  readonly studio: Studio;
  readonly session: Session;
  readonly canEdit: boolean;
  readonly isOver: boolean;
  readonly hasSeries: boolean;
  readonly me: Me | null | undefined;
}): { readonly showFields: boolean; readonly deeds: readonly Deed[]; readonly canCopy: boolean } {
  const { studio, session, canEdit, isOver, hasSeries, me } = input;
  const state = session.state;
  const isComing = state === 'draft' || state === 'open';
  const mayBook =
    can(me, 'bookings.edit', studio.studio_id) && can(me, 'people.view', studio.studio_id);
  const canCopy =
    session.appointment_option_id != null ? mayBook && session.client != null : canEdit;
  return {
    showFields: canEdit && isComing && !isOver,
    deeds: canEdit ? whatCanBeDone(state, hasSeries, isOver) : [],
    canCopy,
  };
}

function Overview(input: OverviewProps) {
  const { studio, session, service, canEdit, isOver, hasSeries, onDo } = input;
  const messages = useMessages();
  const texts = messages.schedulePage;
  const me = useMe();
  const { state } = session;
  const { showFields, deeds, canCopy } = overviewOf({
    studio,
    session,
    canEdit,
    isOver,
    hasSeries,
    me,
  });
  return (
    <>
      <When session={session} />
      <Facts studio={studio} session={session} hidesPlan={showFields} />
      {showFields && (
        <ChangeOne
          studio={studio}
          session={session}
          service={service}
          onSaved={input.onSaved}
          onShowDay={input.onShowDay}
        />
      )}
      <Substitute
        studioId={studio.studio_id}
        session={session}
        onAsk={() => {
          onDo('substitute');
        }}
      />
      {canEdit && state === 'draft' && (
        <OpenIt studio={studio} session={session} onDone={input.onSaved} />
      )}
      <Row>
        {input.onMove !== undefined && (
          <Button quiet onPress={input.onMove}>
            {messages.calendarPage.moving.move}
          </Button>
        )}
        {canCopy && input.onCopy !== undefined && (
          <Button quiet onPress={input.onCopy}>
            {texts.copy}
          </Button>
        )}
        {deeds.map((doing) => (
          <Button
            key={doing}
            quiet
            onPress={() => {
              onDo(doing);
            }}
          >
            {texts[TEXT_OF[doing]]}
          </Button>
        ))}
      </Row>
      <WhoComes studio={studio} session={session} />
    </>
  );
}

function When({ session }: { session: Session }) {
  const language = useLanguage();
  const { day, time } = session.when;
  return <p>{`${dayText(day, language)}, ${spanText(time, session.plan.minutes, language)}`}</p>;
}

function Facts({
  studio,
  session,
  hidesPlan,
}: {
  studio: Studio;
  session: Session;
  hidesPlan: boolean;
}) {
  const messages = useMessages();
  const { schedulePage: texts, deskPage } = messages;
  const { nameOf } = useStaff(studio.studio_id);
  const isOwn = useIsOwn();
  const { plan, booked, kept, waiting } = session;
  const facts = [
    texts.states[session.state],
    !hidesPlan && texts.minutes(plan.minutes),
    deskPage.booked(booked - kept, plan.capacity + plan.online_capacity),
    waiting > 0 && deskPage.waiting(waiting),
    !hidesPlan && nameOf(plan.instructor_id),
    !hidesPlan && studio.rooms.find((one) => one.room_id === plan.room_id)?.name,
    isOwn(session) && texts.yours,
  ];
  return (
    <>
      <p>{facts.filter(Boolean).join(' · ')}</p>
      {session.cancelled_reason != null && <Note>{session.cancelled_reason}</Note>}
      {session.series_id != null && (
        <Note>{session.changed ? texts.changedByHand : texts.repeats}</Note>
      )}
    </>
  );
}

/** Shows a draft to everyone. */
function OpenIt({
  studio,
  session,
  onDone,
}: Pick<About, 'studio' | 'session'> & { onDone: () => void }) {
  const texts = useMessages().schedulePage;
  const { studio_id } = studio;
  const { session_id } = session;
  return (
    <ActButton path="/api/v1/sessions/open" input={{ studio_id, session_id }} onDone={onDone}>
      {texts.open}
    </ActButton>
  );
}

interface ChangeOneProps extends Pick<About, 'studio' | 'session'> {
  readonly service: Service | undefined;
  readonly back?: ReactNode;
  readonly onSaved: () => void;
  readonly onShowDay: (day: string) => void;
}

function formChanged(a: Session, b: Session): boolean {
  const one = a.plan;
  const two = b.plan;
  return (
    a.version !== b.version ||
    a.when.day !== b.when.day ||
    a.when.time !== b.when.time ||
    one.time !== two.time ||
    one.minutes !== two.minutes ||
    one.capacity !== two.capacity ||
    one.online_capacity !== two.online_capacity ||
    one.room_id !== two.room_id ||
    one.instructor_id !== two.instructor_id
  );
}

function ChangeOne({ studio, session, service, back, onSaved, onShowDay }: ChangeOneProps) {
  const texts = useMessages().schedulePage;
  const box = useRef<HTMLDivElement>(null);
  const pending = useRef(false);
  const latest = useRef(session);
  const typedDay = useRef(session.when.day);
  const [form, setForm] = useState<{ readonly session: Session; readonly revision: number }>({
    session,
    revision: 0,
  });
  useEffect(() => {
    latest.current = session;
    if (!formChanged(session, form.session)) {
      return;
    }
    const dirty = box.current !== null && hasTyped(box.current);
    if (!dirty || pending.current) {
      setForm((one) => ({ session, revision: one.revision + 1 }));
      pending.current = false;
      typedDay.current = session.when.day;
    }
  }, [session, form.session]);
  const onDone = () => {
    const next = latest.current;
    const savedDay = typedDay.current;
    if (formChanged(next, form.session)) {
      setForm((one) => ({ session: next, revision: one.revision + 1 }));
      pending.current = false;
      typedDay.current = next.when.day;
    } else {
      pending.current = true;
    }
    onSaved();
    if (savedDay !== form.session.when.day && isDay(savedDay)) {
      onShowDay(savedDay);
    }
  };
  return (
    <div key={form.revision} ref={box} className={style['form']}>
      <ActForm
        path="/api/v1/sessions/change"
        version={form.session.version}
        read={(typed, opened) => ({
          studio_id: studio.studio_id,
          session_id: form.session.session_id,
          day: typed.text('day'),
          plan: readPlan(typed),
          version: opened,
        })}
        onDone={onDone}
        more={back}
      >
        <TextField
          name="day"
          type="date"
          label={texts.day}
          value={form.session.when.day}
          onType={(text) => {
            typedDay.current = text;
          }}
        />
        <PlanFields studio={studio} service={service} plan={form.session.plan} />
      </ActForm>
    </div>
  );
}

/** What happens to those who come, before it is cancelled and cannot be taken back. */
function WhoHears({ session }: { session: Session }) {
  const texts = useMessages().schedulePage.calledOff;
  const { booked, waiting, appointment_option_id, plan, clients_are_told } = session;
  const isClass = appointment_option_id == null && plan.instructor_id != null;
  return (
    <>
      <p>
        {[
          booked + waiting === 0 && texts.nobody,
          booked > 0 && texts.booked(booked),
          waiting > 0 && texts.waiting(waiting),
          booked + waiting > 0 && (clients_are_told ? texts.emails : texts.noEmails),
          booked > 0 && texts.visitBack,
        ]
          .filter((line) => line !== false)
          .join(' ')}
      </p>
      {isClass && <p>{texts.instructor}</p>}
    </>
  );
}

interface Shared extends About {
  readonly service: Service | undefined;
  readonly back: ReactNode;
  readonly onDone: () => void;
}

function CancelOne({ studio, session, back, onDone }: Shared) {
  const texts = useMessages().schedulePage;
  return (
    <div className={style['form']}>
      <ActForm
        path="/api/v1/sessions/cancel"
        submit={texts.cancelOne}
        read={(typed) => ({
          studio_id: studio.studio_id,
          session_id: session.session_id,
          reason: typed.text('reason'),
        })}
        onDone={onDone}
        more={back}
      >
        <WhoHears session={session} />
        <TextField name="reason" label={texts.reason} hint={texts.calledOff.reasonStays} />
      </ActForm>
    </div>
  );
}

function ChangeSeries({
  studio,
  session,
  service,
  today,
  series,
  back,
  onDone,
}: Shared & { series: Series }) {
  const texts = useMessages().schedulePage;
  const tomorrow = later(today, 1);
  const { day } = session.when;
  return (
    <div className={style['form']}>
      <ActForm
        path="/api/v1/series/change"
        version={series.version}
        read={(typed, opened) => ({
          studio_id: studio.studio_id,
          series_id: series.series_id,
          from: typed.text('from'),
          repeats: readRepeats(typed, series.repeats.every_weeks),
          plan: readPlan(typed),
          // Other days in this form are other days, and not the same ones moved.
          shift_days: 0,
          version: opened,
        })}
        onDone={onDone}
        more={back}
      >
        <TextField
          name="from"
          type="date"
          label={texts.firstDay}
          value={day > tomorrow ? day : tomorrow}
        />
        <RepeatFields repeats={series.repeats} />
        <PlanFields studio={studio} service={service} plan={series.plan} />
      </ActForm>
    </div>
  );
}

function EndSeries({ studio, session, today, series, back, onDone }: Shared & { series: Series }) {
  const texts = useMessages().schedulePage;
  const { day } = session.when;
  return (
    <div className={style['form']}>
      <ActForm
        path="/api/v1/series/end"
        submit={texts.endSeries}
        version={series.version}
        read={(typed, opened) => ({
          studio_id: studio.studio_id,
          series_id: series.series_id,
          last_day: typed.text('last_day'),
          version: opened,
        })}
        onDone={onDone}
        more={back}
      >
        <p>{texts.calledOff[session.clients_are_told ? 'series' : 'seriesUntold']}</p>
        <TextField
          name="last_day"
          type="date"
          label={texts.lastDay}
          value={day > today ? day : today}
        />
      </ActForm>
    </div>
  );
}

/** To the page where the desk checks people in, with who comes right here. */
function WhoComes({ studio, session }: Pick<About, 'studio' | 'session'>) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const isOwn = useIsOwn();
  const id = useId();
  const { session_id, state, when } = session;
  if (state === 'draft' || !(isOwn(session) || can(me, 'bookings.edit', studio.studio_id))) {
    return null;
  }
  return (
    <section aria-labelledby={id}>
      <h3 id={id}>
        <Link
          to="/today"
          search={{ studio: studio.studio_id, day: when.day, session: session_id }}
          className={style['whoLink']}
        >
          {texts.whoComes}
        </Link>
      </h3>
      <RosterContent studio={studio} session={session} />
    </section>
  );
}

function RosterContent({ studio, session }: Pick<About, 'studio' | 'session'>) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const reading = useRead('/api/v1/desk/roster', {
    studio_id: studio.studio_id,
    session_id: session.session_id,
  });
  const isOpen = session.state === 'open';
  const isPrivate = session.appointment_option_id != null;
  const mayBook =
    can(me, 'bookings.edit', studio.studio_id) &&
    can(me, 'people.view', studio.studio_id) &&
    isOpen &&
    !isPrivate;
  return (
    <>
      <Shown reading={reading} isQuiet>
        {({ items, check_in_open }) =>
          items.length === 0 ? (
            <p>{texts.nobody}</p>
          ) : (
            <List>
              {items.map((line) => (
                <OneLine key={line.booking_id} studio={studio} line={line} isOpen={check_in_open} />
              ))}
            </List>
          )
        }
      </Shown>
      {mayBook && <BookSomeone studio={studio} session={session} />}
    </>
  );
}

function OneLine({ studio, line, isOpen }: { studio: Studio; line: Line; isOpen: boolean }) {
  const texts = useMessages().deskPage;
  return (
    <Item actions={<CheckIn studio={studio} line={line} isOpen={isOpen} />}>
      <WithFace name={line} photo={line.photo}>
        <strong>{fullName(line)}</strong>
        <Note>
          {[texts.states[line.state], line.by_themselves && texts.bySelf]
            .filter(Boolean)
            .join(' · ')}
        </Note>
      </WithFace>
    </Item>
  );
}
