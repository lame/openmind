import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useReadIf } from '../../api/hooks.ts';
import { momentOn, onClock } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { can, useMe } from '../../parts/me.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOffer } from '../../parts/company.ts';
import { LongTextField, TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { PlanFields, readPlan, usualPlan } from '../../parts/plan-fields.tsx';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Row, Stack } from '../../ui/page.tsx';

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

/** What was not touched stays the same moment, also in the hour that a clock change repeats. */
export function readUntil(typed: Typed, zone: string, before?: string): string {
  const said = { day: typed.text('join_until'), time: typed.text('until_time') };
  const was = before === undefined ? undefined : onClock(zone, before);
  return before !== undefined && was?.day === said.day && was.time === said.time
    ? before
    : momentOn(zone, said);
}

/** Which of the two is asked for depends on where the course is held. */
export const PLAN_MARKS = { 'plan.capacity': ['plan.capacity', 'plan.online_capacity'] };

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
            join_until: readUntil(typed, studio.time_zone, run.join_until),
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
        {left > 0 && <LeftOut studio={studio} run={run} people={added.not_booked} />}
        <Row>{cancel}</Row>
      </Stack>
    );
  }
  if (service === undefined) {
    return <Row>{cancel}</Row>;
  }
  const last = run.sessions.at(-1);
  const usual = usualPlan(service);
  // Everyone who joined needs a place in it.
  const enough = (places: number): number => (places === 0 ? 0 : Math.max(places, run.places));
  return (
    <ActForm
      path="/api/v1/courses/sessions/create"
      submit={texts.addSession}
      needs={() => ['day', 'plan.time']}
      marks={PLAN_MARKS}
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
        plan={{
          ...usual,
          capacity: enough(usual.capacity),
          online_capacity: enough(usual.online_capacity),
          time: last?.when.time ?? usual.time,
        }}
      />
    </ActForm>
  );
}

/** Those the desk has to talk to, for a reader who may see who joined. */
function LeftOut({ studio, run, people }: About & { people: readonly string[] }) {
  const canSee = can(useMe(), 'bookings.edit', studio.studio_id);
  const { outcome } = useReadIf(canSee, '/api/v1/courses/people', {
    studio_id: studio.studio_id,
    course_run_id: run.course_run_id,
  });
  const joined = outcome?.type === 'ok' ? outcome.value.items : [];
  const names = new Map(joined.map((one) => [one.person_id, fullName(one)]));
  return (
    <List>
      {people
        .filter((person) => names.has(person))
        .map((person) => (
          <Item key={person}>{names.get(person)}</Item>
        ))}
    </List>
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
