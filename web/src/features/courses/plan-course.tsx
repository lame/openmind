import { type ReactNode, useState } from 'react';
import { dayIn, dayText, later, placeInWeek } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer } from '../../parts/company.ts';
import { ChoicesField, Form, SelectField, TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS, PlanFields, readPlan, usualPlan } from '../../parts/plan-fields.tsx';
import { found } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Button, Row, Stack } from '../../ui/page.tsx';
import { JoinUntilFields, PLAN_MARKS, readUntil } from './change-course.tsx';

const MOST_DAYS = 60;

/** Asks first on which days, then how each of them is held. */
export function PlanCourse({ studio }: { studio: Studio }) {
  const texts = useMessages().coursesPage;
  const { services } = useOffer();
  const joined = services.filter(({ kind }) => kind === 'course' || kind === 'workshop');
  return (
    <OpenForm label={texts.plan}>
      {(close, cancel) =>
        joined.length === 0 ? (
          <Stack>
            <p>{texts.needsService}</p>
            <Row>{cancel}</Row>
          </Stack>
        ) : (
          <Steps studio={studio} services={joined} onDone={close} cancel={cancel} />
        )
      }
    </OpenForm>
  );
}

interface Planning {
  readonly studio: Studio;
  readonly services: readonly Service[];
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

function Steps(planning: Planning) {
  const [days, setDays] = useState<readonly string[]>([]);
  return days.length === 0 ? (
    <WhichDays {...planning} onDays={setDays} />
  ) : (
    <HowHeld
      {...planning}
      days={days}
      onBack={() => {
        setDays([]);
      }}
    />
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

function WhichDays({ studio, cancel, onDays }: Planning & { onDays: (days: string[]) => void }) {
  const messages = useMessages();
  const texts = messages.coursesPage;
  const { now } = usePlatform();
  const check = (typed: Typed) => {
    const { length } = daysOf(typed);
    if (length > 0 && length <= MOST_DAYS) {
      return [];
    }
    return [found('weekdays', 'wrong_form', length === 0 ? texts.noDays : texts.tooMany)];
  };
  const tomorrow = later(dayIn(studio.time_zone, now()), 1);
  return (
    <Form
      acting={{ busy: false, failure: undefined }}
      submit={texts.next}
      needs={() => ['from', 'until']}
      check={check}
      onSend={(typed) => {
        onDays(daysOf(typed));
      }}
      more={cancel}
    >
      <TextField name="from" type="date" label={texts.firstDay} value={tomorrow} />
      <TextField name="until" type="date" label={texts.lastDay} value={tomorrow} />
      <ChoicesField
        name="weekdays"
        kind="any"
        label={texts.weekdays}
        chosen={DAYS.filter((_, place) => place === placeInWeek(tomorrow))}
        choices={DAYS.map((day) => [day, messages.schedulePage.weekdays[day]])}
      />
    </Form>
  );
}

function HowHeld({
  studio,
  services,
  days,
  cancel,
  onBack,
  onDone,
}: Planning & { days: readonly string[]; onBack: () => void }) {
  const texts = useMessages().coursesPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const [picked, setPicked] = useState<string>();
  const service = services.find(({ service_id }) => service_id === picked) ?? services[0];
  if (service === undefined) {
    return null;
  }
  return (
    <ActForm
      path="/api/v1/courses/create"
      submit={texts.plan}
      wholes={['places']}
      marks={PLAN_MARKS}
      needs={(typed) => [
        'days',
        'plan.time',
        // Both, or neither.
        ...(typed.text('join_until') === '' && typed.text('until_time') === ''
          ? []
          : ['join_until', 'until_time']),
      ]}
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
      more={
        <>
          <Button quiet onPress={onBack}>
            {texts.otherDays}
          </Button>
          {cancel}
        </>
      }
    >
      <SelectField
        name="service_id"
        label={texts.course}
        value={service.service_id}
        choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
        onPick={setPicked}
      />
      <ChoicesField
        name="days"
        kind="any"
        label={texts.whichDays}
        chosen={days}
        choices={days.map((day) => [day, dayText(day, language)])}
      />
      <PlanFields
        key={service.service_id}
        studio={studio}
        service={service}
        plan={usualPlan(service)}
      />
      <TextField
        key={`places ${service.service_id}`}
        name="places"
        type="number"
        label={texts.places}
        value={service.default_capacity}
      />
      <JoinUntilFields zone={studio.time_zone} until={null} />
      <Tick name="single_visits" label={texts.single} on={false} />
      <Tick name="draft" label={texts.draft} on={false} />
    </ActForm>
  );
}
