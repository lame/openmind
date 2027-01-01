import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { placeInWeek } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { Form, SelectField, TextField } from '../../parts/form.tsx';
import { useRules } from '../../parts/use-rules.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Tick } from '../../ui/field.tsx';
import { Button, Dialog, Onward } from '../../ui/page.tsx';
import {
  DAYS,
  PlanFields,
  RepeatFields,
  readPlan,
  readRepeats,
  usualPlan,
} from '../../parts/plan-fields.tsx';

const OFTEN = { once: 0, weekly: 1, second: 2 } as const;
type Often = keyof typeof OFTEN;
const isOften = (text: string): text is Often => text in OFTEN;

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

/** Plans something once, or as a series. */
export function NewDialog({
  studio,
  day,
  onClose,
}: {
  studio: Studio;
  day: string;
  onClose: () => void;
}) {
  const messages = useMessages();
  const texts = messages.schedulePage;
  const { services, nameOf } = useOffer();
  const once = useAct('/api/v1/sessions/create');
  const series = useAct('/api/v1/series/create');
  const [often, setOften] = useState<Often>('weekly');
  const [picked, setPicked] = useState<string>();
  const checkOnce = useRules('/api/v1/sessions/create', readOnce);
  const checkSeries = useRules('/api/v1/series/create', (typed) => readSeries(typed, often));
  const planned = services.filter(({ kind }) => kind !== 'appointment' && kind !== 'rental');
  const service = planned.find((one) => one.service_id === picked) ?? planned[0];
  const cancel = (
    <Button quiet onPress={onClose}>
      {messages.cancel}
    </Button>
  );
  if (service === undefined) {
    return (
      <Dialog title={texts.plan} onClose={onClose}>
        <p>{texts.noServices}</p>
        <Onward>
          <Link to="/settings/offer">{texts.toOffer}</Link>
        </Onward>
        {cancel}
      </Dialog>
    );
  }
  const send = async (typed: Typed) => {
    const ids = { studio_id: studio.studio_id, service_id: service.service_id };
    const outcome =
      often === 'once'
        ? await once.act({ ...ids, ...readOnce(typed) })
        : await series.act({ ...ids, ...readSeries(typed, often) });
    if (outcome.type === 'ok') {
      onClose();
    }
  };
  const isOnce = often === 'once';
  const weekday = DAYS.filter((_, place) => place === placeInWeek(day));
  return (
    <Dialog title={texts.plan} onClose={onClose}>
      <Form
        acting={isOnce ? once : series}
        submit={messages.save}
        check={isOnce ? checkOnce : checkSeries}
        onSend={(typed) => void send(typed)}
        more={cancel}
      >
        <SelectField
          name="service_id"
          label={texts.class}
          value={service.service_id}
          choices={planned.map(({ service_id }) => [service_id, nameOf(service_id)])}
          onPick={setPicked}
        />
        <SelectField
          name="often"
          label={texts.howOften}
          value={often}
          choices={[
            ['once', texts.often.once],
            ['weekly', texts.often.weekly],
            ['second', texts.often.second],
          ]}
          onPick={(value) => {
            if (isOften(value)) {
              setOften(value);
            }
          }}
        />
        <TextField
          key={isOnce ? 'day' : 'from'}
          name={isOnce ? 'day' : 'from'}
          type="date"
          label={isOnce ? texts.day : texts.firstDay}
          value={day}
        />
        {!isOnce && <RepeatFields repeats={{ days: weekday, every_weeks: 1, until: null }} />}
        <PlanFields
          key={service.service_id}
          studio={studio}
          service={service}
          plan={usualPlan(service)}
        />
        {isOnce && <Tick name="draft" label={texts.draft} on={false} />}
      </Form>
    </Dialog>
  );
}
