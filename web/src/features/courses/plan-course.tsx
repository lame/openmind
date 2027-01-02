import { type ReactNode, useState } from 'react';
import { dayIn, dayText, later, placeInWeek } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField, TickField } from '../../parts/form.tsx';
import { KeptOnlyIf, useKept } from '../../parts/kept.tsx';
import type { Check } from '../../parts/live-check.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS, PlanFields, readPlan, usualPlan } from '../../parts/plan-fields.tsx';
import { StartForm } from '../../parts/started.tsx';
import { Step, type Steps } from '../../parts/steps.tsx';
import { found } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Row, Stack } from '../../ui/page.tsx';
import { JoinUntilFields, PLAN_MARKS, readUntil } from './change-course.tsx';

const MOST_DAYS = 60;

/** Asks first on which days, then how each of them is held, and at last who can join. */
export function PlanCourse({ studio }: { studio: Studio }) {
  const texts = useMessages().coursesPage;
  const { services, isRead } = useOffer();
  const joined = services.filter(({ kind }) => kind === 'course' || kind === 'workshop');
  if (!isRead) {
    return null;
  }
  return joined.length === 0 ? (
    <OpenForm label={texts.plan}>
      {(_, cancel) => (
        <Stack>
          <p>{texts.needsService}</p>
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  ) : (
    <StartForm label={texts.plan} procedure="course" about={studio.studio_id} titles={texts.steps}>
      {(steps, close, cancel) => (
        <PlanForm studio={studio} services={joined} steps={steps} onDone={close} cancel={cancel} />
      )}
    </StartForm>
  );
}

/** Each day of the week that was ticked, from one day to another. One more than fits says that it is
 * too many. */
function daysOf(typed: Typed): string[] {
  const [first, last] = [typed.text('from'), typed.text('until')];
  const weekdays = typed.all('weekdays');
  const days: string[] = [];
  if (weekdays.length === 0) {
    return days;
  }
  for (
    let day = first;
    day !== '' && day <= last && days.length <= MOST_DAYS;
    day = later(day, 1)
  ) {
    if (weekdays.includes(DAYS[placeInWeek(day)] ?? '')) {
      days.push(day);
    }
  }
  return days;
}

function DaysFields({ studio }: { studio: Studio }) {
  const messages = useMessages();
  const texts = messages.coursesPage;
  const { now } = usePlatform();
  const tomorrow = later(dayIn(studio.time_zone, now()), 1);
  return (
    <>
      <TextField name="from" type="date" label={texts.firstDay} value={tomorrow} />
      <TextField name="until" type="date" label={texts.lastDay} value={tomorrow} />
      <ChoicesField
        name="weekdays"
        kind="any"
        label={texts.weekdays}
        chosen={DAYS.filter((_, place) => place === placeInWeek(tomorrow))}
        choices={DAYS.map((day) => [day, messages.schedulePage.weekdays[day]])}
      />
    </>
  );
}

/** Too few or too many days say so where the days of the week are picked. */
function useDaysCheck(): Check {
  const texts = useMessages().coursesPage;
  return (typed) => {
    const { length } = daysOf(typed);
    if (length > 0 && length <= MOST_DAYS) {
      return [];
    }
    return [found('weekdays', 'wrong_form', length === 0 ? texts.noDays : texts.tooMany)];
  };
}

const needsOfPlan = (typed: Typed): string[] => [
  'from',
  'until',
  'days',
  'plan.time',
  // Both, or neither.
  ...(typed.text('join_until') === '' && typed.text('until_time') === ''
    ? []
    : ['join_until', 'until_time']),
];

/** The days that the first step came to. One can be left out, such as a holiday. */
function EachDay({ days }: { days: readonly string[] }) {
  const texts = useMessages().coursesPage;
  const language = useLanguage();
  const [before] = useState(days);
  return (
    <KeptOnlyIf is={String(days) === String(before)}>
      <ChoicesField
        key={String(days)}
        name="days"
        kind="any"
        label={texts.whichDays}
        chosen={days}
        choices={days.map((day) => [day, dayText(day, language)])}
      />
    </KeptOnlyIf>
  );
}

function PlanForm({
  studio,
  services,
  steps,
  cancel,
  onDone,
}: {
  studio: Studio;
  services: readonly Service[];
  steps: Steps;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().coursesPage;
  const { nameOf } = useOffer();
  const check = useDaysCheck();
  const before = useKept('service_id')?.[0] ?? services[0]?.service_id;
  const [picked, setPicked] = useState(before);
  const service = services.find(({ service_id }) => service_id === picked) ?? services[0];
  if (service === undefined) {
    return null;
  }
  return (
    <ActForm
      path="/api/v1/courses/create"
      steps={steps}
      submit={texts.plan}
      wholes={['places']}
      marks={PLAN_MARKS}
      needs={needsOfPlan}
      check={check}
      read={(typed) => ({
        studio_id: studio.studio_id,
        service_id: service.service_id,
        days: typed.all('days'),
        plan: readPlan(typed),
        places: typed.number('places'),
        join_until: typed.text('join_until') === '' ? null : readUntil(typed, studio.time_zone),
        single_visits: typed.isOn('single_visits'),
        draft: typed.isOn('draft'),
      })}
      onDone={onDone}
      more={cancel}
    >
      <Step at={0}>
        <DaysFields studio={studio} />
      </Step>
      <KeptOnlyIf is={service.service_id === before}>
        <Step at={1}>
          <SelectField
            name="service_id"
            label={texts.course}
            value={service.service_id}
            choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
            onPick={setPicked}
          />
          {steps.now !== null && <EachDay days={daysOf(steps.now)} />}
          <PlanFields
            key={service.service_id}
            studio={studio}
            service={service}
            plan={usualPlan(service)}
          />
        </Step>
        <Step at={2}>
          <TextField
            key={`places ${service.service_id}`}
            name="places"
            type="number"
            label={texts.places}
            value={service.default_capacity}
          />
          <JoinUntilFields zone={studio.time_zone} until={null} />
          <TickField name="single_visits" label={texts.single} on={false} />
          <TickField name="draft" label={texts.draft} on={false} />
        </Step>
      </KeptOnlyIf>
    </ActForm>
  );
}
