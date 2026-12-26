import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { momentOn, onClock } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOffer } from '../../parts/company.ts';
import { LongTextField, TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { PlanFields, readPlan, usualPlan } from '../../parts/plan-fields.tsx';
import { Tick } from '../../ui/field.tsx';
import { Row, Stack } from '../../ui/page.tsx';

interface About {
  readonly studio: Studio;
  readonly run: Schemas['CourseRunInfo'];
}

/** The last moment to join, on the clock of the studio. */
export function JoinUntilFields({ zone, until }: { zone: string; until: string | null }) {
  const texts = useMessages().coursesPage;
  const now = until === null ? undefined : onClock(zone, until);
  return (
    <>
      <TextField
        name="join_until"
        type="date"
        label={texts.joinUntilDay}
        hint={until === null ? texts.joinUntilHint : undefined}
        value={now?.day}
      />
      <TextField name="until_time" type="time" label={texts.joinUntilTime} value={now?.time} />
    </>
  );
}

export const readUntil = (typed: Typed, zone: string): string =>
  momentOn(zone, { day: typed.text('join_until'), time: typed.text('until_time') });

export function ChangeRun({ studio, run }: About) {
  const messages = useMessages();
  const texts = messages.coursesPage;
  const { nameOf } = useOffer();
  const name = nameOf(run.service_id);
  const label = messages.settingsPage.change;
  return (
    <OpenForm label={label} said={`${label}: ${name}`} title={name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/courses/change"
          version={run.version}
          needs={() => ['join_until', 'until_time']}
          wholes={['places']}
          read={(typed, opened) => ({
            studio_id: studio.studio_id,
            course_run_id: run.course_run_id,
            places: typed.number('places'),
            join_until: readUntil(typed, studio.time_zone),
            single_visits: typed.isOn('single_visits'),
            version: opened,
          })}
          onDone={close}
          more={cancel}
        >
          <TextField name="places" type="number" label={texts.places} value={run.places} />
          <JoinUntilFields zone={studio.time_zone} until={run.join_until} />
          <Tick name="single_visits" label={texts.single} on={run.single_visits} />
        </ActForm>
      )}
    </OpenForm>
  );
}

export function AddSession(about: About) {
  const texts = useMessages().coursesPage;
  const { nameOf } = useOffer();
  const name = nameOf(about.run.service_id);
  return (
    <OpenForm label={texts.addSession} said={`${texts.addSession}: ${name}`} title={name} isShow>
      {(_, cancel) => <SessionForm {...about} cancel={cancel} />}
    </OpenForm>
  );
}

/** It stays open afterwards, because it says who has no place in the new session. */
function SessionForm({ studio, run, cancel }: About & { cancel: ReactNode }) {
  const texts = useMessages().coursesPage;
  const { services } = useOffer();
  const [added, setAdded] = useState<Schemas['CourseSessionAdded']>();
  const service = services.find(({ service_id }) => service_id === run.service_id);
  if (added !== undefined) {
    const left = added.not_booked.length;
    return (
      <Stack>
        <p role="status">
          {texts.added(added.booked)} {left > 0 && texts.notAdded(left)}
        </p>
        <Row>{cancel}</Row>
      </Stack>
    );
  }
  if (service === undefined) {
    return <Row>{cancel}</Row>;
  }
  const last = run.sessions.at(-1);
  const usual = usualPlan(service);
  return (
    <ActForm
      path="/api/v1/courses/sessions/create"
      submit={texts.addSession}
      needs={() => ['day', 'plan.time']}
      read={(typed) => ({
        studio_id: studio.studio_id,
        course_run_id: run.course_run_id,
        day: typed.text('day'),
        plan: readPlan(typed),
      })}
      onDone={setAdded}
      more={cancel}
    >
      <TextField name="day" type="date" label={texts.day} value={last?.when.day} />
      <PlanFields
        studio={studio}
        service={service}
        plan={{ ...usual, time: last?.when.time ?? usual.time }}
      />
    </ActForm>
  );
}

export function CancelRun({ studio, run }: About) {
  const texts = useMessages().coursesPage;
  const { nameOf } = useOffer();
  const name = nameOf(run.service_id);
  return (
    <OpenForm label={texts.cancel} said={`${texts.cancel}: ${name}`} title={name} isShow>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/courses/cancel"
          submit={texts.cancel}
          read={(typed) => ({
            studio_id: studio.studio_id,
            course_run_id: run.course_run_id,
            reason: typed.text('reason'),
          })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.cancelWhy}</p>
          <LongTextField name="reason" label={texts.reason} />
        </ActForm>
      )}
    </OpenForm>
  );
}
