import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayText, later, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { type Service, useOffer } from '../../parts/company.ts';
import { TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { Button, Dialog, Note, Row } from '../../ui/page.tsx';
import { AskForSubstitute, Substitute } from './find-substitute.tsx';
import { PlanFields, RepeatFields, readPlan, readRepeats } from '../../parts/plan-fields.tsx';

type Session = Schemas['OfficeSession'];
type Series = Schemas['SeriesInfo'];
type Doing = 'nothing' | 'substitute' | Deed;

interface About {
  readonly studio: Studio;
  readonly session: Session;
  readonly today: string;
}

/** What it is a part of, if it repeats. */
function useSeries({ studio, session }: About): Series | undefined {
  const { outcome } = useRead('/api/v1/series', { studio_id: studio.studio_id });
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  return all.find(({ series_id }) => series_id === session.series_id);
}

/** One planned time, and what can be done with it or with its series. */
export function SessionDialog({
  canEdit,
  onClose,
  ...about
}: About & { canEdit: boolean; onClose: () => void }) {
  const messages = useMessages();
  const language = useLanguage();
  const { services, nameOf } = useOffer();
  const [doing, setDoing] = useState<Doing>('nothing');
  const { session, studio } = about;
  const series = useSeries(about);
  const service = services.find(({ service_id }) => service_id === session.service_id);
  const { day, time } = session.when;
  const back = (
    <Button
      quiet
      onPress={() => {
        setDoing('nothing');
      }}
    >
      {messages.schedulePage.goBack}
    </Button>
  );
  const shared = { ...about, service, back, onDone: onClose };
  return (
    <Dialog title={nameOf(session.service_id)} onClose={onClose}>
      <p>
        {dayText(day, language)}, {timeText(time, language)}
      </p>
      {doing === 'nothing' && (
        <Overview
          {...about}
          hasSeries={series !== undefined}
          canEdit={canEdit}
          onDo={setDoing}
          onClose={onClose}
        />
      )}
      {doing === 'substitute' && (
        <AskForSubstitute
          studioId={studio.studio_id}
          session={session}
          back={back}
          onClose={onClose}
        />
      )}
      {doing === 'change' && <ChangeOne {...shared} />}
      {doing === 'cancel' && <CancelOne {...shared} />}
      {doing === 'change-series' && series !== undefined && (
        <ChangeSeries {...shared} series={series} />
      )}
      {doing === 'end-series' && series !== undefined && <EndSeries {...shared} series={series} />}
    </Dialog>
  );
}

function Overview({
  studio,
  session,
  hasSeries,
  canEdit,
  onDo,
  onClose,
}: About & {
  hasSeries: boolean;
  canEdit: boolean;
  onDo: (doing: Doing) => void;
  onClose: () => void;
}) {
  const messages = useMessages();
  const { state } = session;
  return (
    <>
      <Facts studio={studio} session={session} />
      <Substitute
        studioId={studio.studio_id}
        session={session}
        onAsk={() => {
          onDo('substitute');
        }}
      />
      {canEdit && state === 'draft' && <OpenIt studio={studio} session={session} />}
      <Row>
        {canEdit &&
          whatCanBeDone(state, hasSeries).map((doing) => (
            <Button
              key={doing}
              quiet
              onPress={() => {
                onDo(doing);
              }}
            >
              {messages.schedulePage[TEXT_OF[doing]]}
            </Button>
          ))}
        <Button quiet onPress={onClose}>
          {messages.close}
        </Button>
      </Row>
    </>
  );
}

const TEXT_OF = {
  change: 'changeOne',
  cancel: 'cancelOne',
  'change-series': 'changeSeries',
  'end-series': 'endSeries',
} as const;

type Deed = keyof typeof TEXT_OF;

function whatCanBeDone(state: Session['state'], hasSeries: boolean): readonly Deed[] {
  const isComing = state === 'draft' || state === 'open';
  return [
    ...(isComing ? (['change', 'cancel'] as const) : []),
    ...(hasSeries ? (['change-series', 'end-series'] as const) : []),
  ];
}

function Facts({ studio, session }: Pick<About, 'studio' | 'session'>) {
  const texts = useMessages().schedulePage;
  const { plan } = session;
  const room = studio.rooms.find((one) => one.room_id === plan.room_id);
  const facts = [
    texts.states[session.state],
    texts.minutes(plan.minutes),
    texts.places(plan.capacity + plan.online_capacity),
    ...(room === undefined ? [] : [room.name]),
  ];
  return (
    <>
      <p>{facts.join(' · ')}</p>
      {session.cancelled_reason != null && <Note>{session.cancelled_reason}</Note>}
      {session.series_id != null && (
        <Note>{session.changed ? texts.changedByHand : texts.repeats}</Note>
      )}
    </>
  );
}

/** Shows a draft to everyone. */
function OpenIt({ studio, session }: Pick<About, 'studio' | 'session'>) {
  const texts = useMessages().schedulePage;
  const { studio_id } = studio;
  const { session_id } = session;
  return (
    <ActButton path="/api/v1/sessions/open" input={{ studio_id, session_id }}>
      {texts.open}
    </ActButton>
  );
}

interface Shared extends About {
  readonly service: Service | undefined;
  readonly back: ReactNode;
  readonly onDone: () => void;
}

function ChangeOne({ studio, session, service, back, onDone }: Shared) {
  const texts = useMessages().schedulePage;
  return (
    <ActForm
      path="/api/v1/sessions/change"
      version={session.version}
      read={(typed, opened) => ({
        studio_id: studio.studio_id,
        session_id: session.session_id,
        day: typed.text('day'),
        plan: readPlan(typed),
        version: opened,
      })}
      onDone={onDone}
      more={back}
    >
      <TextField name="day" type="date" label={texts.day} value={session.when.day} />
      <PlanFields studio={studio} service={service} plan={session.plan} />
    </ActForm>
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

function CancelOne({ studio, session, back, onDone }: Shared) {
  const texts = useMessages().schedulePage;
  return (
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
    <ActForm
      path="/api/v1/series/change"
      version={series.version}
      read={(typed, opened) => ({
        studio_id: studio.studio_id,
        series_id: series.series_id,
        from: typed.text('from'),
        repeats: readRepeats(typed, series.repeats.every_weeks),
        plan: readPlan(typed),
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
  );
}

function EndSeries({ studio, session, today, series, back, onDone }: Shared & { series: Series }) {
  const texts = useMessages().schedulePage;
  const { day } = session.when;
  return (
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
  );
}
