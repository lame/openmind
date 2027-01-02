import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { dayText, momentOn } from '../../domain/days.ts';
import { spanText } from '../../domain/short-times.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm } from '../../parts/act.tsx';
import type { Service } from '../../parts/company.ts';
import { Form, SelectField, TextField } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import {
  PlanFields,
  type Plan,
  RepeatFields,
  readPlan,
  readRepeats,
} from '../../parts/plan-fields.tsx';
import { type OfficeOption } from '../../parts/staff.ts';
import { PrivateFor, type PrivatePerson } from '../../parts/private-fields.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { Tick } from '../../ui/field.tsx';
import { OFTEN, type Often, isOften } from './plan-values.ts';
import type { PlanResult } from './use-planning.ts';

const wordsOf = (input: {
  readonly messages: Messages;
  readonly language: string;
  readonly name: string;
  readonly day: string;
  readonly time: string;
  readonly minutes: number;
}): string =>
  input.messages.schedulePage.planned(
    input.name,
    `${dayText(input.day, input.language)}, ${spanText(input.time, input.minutes, input.language)}`,
  );

const readOnce = (typed: Typed) => ({
  plan: readPlan(typed),
  day: typed.text('day'),
  draft: typed.isOn('draft'),
});

const readSeries = (typed: Typed, often: Often) => ({
  plan: readPlan(typed),
  from: typed.text('from'),
  repeats: readRepeats(typed, OFTEN[often]),
});

/** Keeps what stood there at first, while the one who typed is told of each change. */
function FixedTextField(input: {
  readonly name: string;
  readonly type: 'date' | 'time';
  readonly label: string;
  readonly value: string;
  readonly onType: (text: string) => void;
}) {
  const [initial] = useState(input.value);
  return (
    <TextField
      name={input.name}
      type={input.type}
      label={input.label}
      value={initial}
      onType={input.onType}
    />
  );
}

export interface ClassFormProps {
  readonly studio: Studio;
  readonly service: Service;
  readonly name: string;
  readonly plan: Plan;
  readonly onPlanChange: (plan: Plan) => void;
  readonly date: string;
  readonly onDate: (text: string) => void;
  readonly often: Often;
  readonly onOften: (often: Often) => void;
  readonly repeatDays: readonly Schemas['Day'][];
  readonly cancel: ReactNode;
  readonly onFinish: (result: PlanResult) => void;
}

/** The fields of a class, once, or as a series. */
export function ClassPlanForm(props: ClassFormProps) {
  const messages = useMessages();
  const language = useLanguage();
  const texts = messages.schedulePage;
  const once = useAct('/api/v1/sessions/create');
  const series = useAct('/api/v1/series/create');
  const checkOnce = useRules('/api/v1/sessions/create', readOnce);
  const checkSeries = useRules('/api/v1/series/create', (typed) => readSeries(typed, props.often));
  const isOnce = props.often === 'once';
  const send = async (typed: Typed) => {
    const base = {
      studio_id: props.studio.studio_id,
      service_id: props.service.service_id,
    };
    const plan = readPlan(typed);
    const day = isOnce ? typed.text('day') : typed.text('from');
    const words = wordsOf({
      messages,
      language,
      name: props.name,
      day,
      time: plan.time,
      minutes: plan.minutes,
    });
    if (isOnce) {
      const outcome = await once.act({ ...base, ...readOnce(typed) });
      if (outcome.type === 'ok') {
        props.onFinish({ sessionId: outcome.value.session_id, words });
      }
      return;
    }
    const outcome = await series.act({ ...base, ...readSeries(typed, props.often) });
    if (outcome.type === 'ok') {
      props.onFinish({ words });
    }
  };
  return (
    <Form
      acting={isOnce ? once : series}
      submit={messages.save}
      check={isOnce ? checkOnce : checkSeries}
      onSend={(typed) => {
        void send(typed);
      }}
      more={props.cancel}
    >
      <SelectField
        name="often"
        label={texts.howOften}
        value={props.often}
        holds
        choices={[
          ['once', texts.often.once],
          ['weekly', texts.often.weekly],
          ['second', texts.often.second],
        ]}
        onPick={(value) => {
          if (isOften(value)) {
            props.onOften(value);
          }
        }}
      />
      <FixedTextField
        key={isOnce ? 'day' : 'from'}
        name={isOnce ? 'day' : 'from'}
        type="date"
        label={isOnce ? texts.day : texts.firstDay}
        value={props.date}
        onType={props.onDate}
      />
      {!isOnce && (
        <RepeatFields
          key={props.repeatDays.join(',')}
          repeats={{ days: props.repeatDays, every_weeks: 1, until: null }}
        />
      )}
      <PlanFields
        key={props.service.service_id}
        studio={props.studio}
        service={props.service}
        plan={props.plan}
        onChange={props.onPlanChange}
      />
      {isOnce && <Tick name="draft" label={texts.draft} on={false} />}
    </Form>
  );
}

export interface PrivateFormProps {
  readonly studio: Studio;
  readonly option: OfficeOption;
  readonly name: string;
  readonly date: string;
  readonly onDate: (text: string) => void;
  readonly time: string;
  readonly onTime: (text: string) => void;
  readonly minutes: number;
  readonly teacher: string | undefined;
  readonly onInstructor: (id: string) => void;
  readonly knownPerson: PrivatePerson | undefined;
  readonly placeId: string | null | undefined;
  readonly cancel: ReactNode;
  readonly onFinish: (result: PlanResult) => void;
}

/** The fields of a private session, for a client that may already be known. */
export function PrivatePlanForm(props: PrivateFormProps) {
  const messages = useMessages();
  const language = useLanguage();
  const texts = messages.deskPage;
  return (
    <PrivateFor
      studio={props.studio}
      cancel={props.cancel}
      option={props.option}
      person={props.knownPerson}
      teacher={props.teacher}
      placeId={props.placeId}
      onInstructor={props.onInstructor}
    >
      {({ read, fields, other }) => (
        <ActForm
          path="/api/v1/appointments/book-for-client"
          submit={messages.save}
          needs={() => ['day', 'time']}
          read={(typed) => ({
            ...read(typed),
            starts_at: momentOn(props.studio.time_zone, {
              day: typed.text('day'),
              time: typed.text('time'),
            }),
            pass_id: null,
            pays_at_desk: typed.isOn('pays_at_desk'),
          })}
          onDone={() => {
            props.onFinish({
              words: wordsOf({
                messages,
                language,
                name: props.name,
                day: props.date,
                time: props.time,
                minutes: props.minutes,
              }),
            });
          }}
          more={other}
        >
          {fields}
          <FixedTextField
            name="day"
            type="date"
            label={texts.day}
            value={props.date}
            onType={props.onDate}
          />
          <FixedTextField
            name="time"
            type="time"
            label={texts.time}
            value={props.time}
            onType={props.onTime}
          />
          <Tick name="pays_at_desk" label={texts.paysHere} on={false} />
        </ActForm>
      )}
    </PrivateFor>
  );
}
