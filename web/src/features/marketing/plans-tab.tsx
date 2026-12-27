import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, dayIn, later } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Note, Section } from '../../ui/page.tsx';
import { type RowForm, Rows } from './rows.tsx';

type Plan = Schemas['MarketingPlanInfo'];
const MEASURES = [
  'visits',
  'sign_ups',
  'bookings',
  'sales',
  'new_clients',
] as const satisfies readonly Schemas['PlanMeasure'][];

export function PlansTab() {
  const texts = useMessages().marketingPage;
  const forms = useForms();
  return (
    <Section title={texts.plans}>
      <Note>{texts.plansMean}</Note>
      <Shown reading={useRead('/api/v1/marketing/plans')}>
        {({ items }) => (
          <Rows
            rows={items}
            idOf={({ plan_id }) => plan_id}
            nameOf={({ name }) => name}
            empty={texts.noPlans}
            forms={() => forms}
          >
            {(plan) => <PlanFacts plan={plan} />}
          </Rows>
        )}
      </Shown>
      <OpenForm label={texts.addPlan}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/marketing/plans/create"
            read={readPlan}
            onDone={close}
            more={cancel}
          >
            <PlanFields />
          </ActForm>
        )}
      </OpenForm>
    </Section>
  );
}

function useForms(): readonly RowForm<Plan>[] {
  const messages = useMessages();
  const texts = messages.marketingPage;
  return [
    {
      label: texts.change,
      show: (plan, close, cancel) => <ChangePlan plan={plan} close={close} cancel={cancel} />,
    },
    {
      label: messages.remove,
      show: ({ plan_id }, close, cancel) => (
        <ActForm
          path="/api/v1/marketing/plans/archive"
          submit={messages.remove}
          read={() => ({ plan_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.removesPlan}</p>
        </ActForm>
      ),
    },
  ];
}

function PlanFacts({ plan: { plan_id, name, first_day, last_day, goal } }: { plan: Plan }) {
  const texts = useMessages().marketingPage;
  const language = useLanguage();
  return (
    <>
      <strong>
        <Link to="/marketing/plans/$plan" params={{ plan: plan_id }}>
          {name}
        </Link>
      </strong>
      <Note>{texts.fromTo(dateText(first_day, language), dateText(last_day, language))}</Note>
      {goal != null && (
        <Note>
          {texts.goal}: {goal.target.toLocaleString(language)} · {texts.measures[goal.measure]}
        </Note>
      )}
    </>
  );
}

function ChangePlan({ plan, close, cancel }: { plan: Plan; close: () => void; cancel: ReactNode }) {
  const { plan_id, version } = plan;
  return (
    <ActForm
      path="/api/v1/marketing/plans/change"
      read={(typed) => ({ ...readPlan(typed), plan_id, version })}
      onDone={close}
      more={cancel}
    >
      <PlanFields plan={plan} />
    </ActForm>
  );
}

function readPlan(typed: Typed): Schemas['CreateMarketingPlan'] {
  const measure = MEASURES.find((one) => one === typed.text('goal.measure'));
  const target = Math.max(0, typed.number('goal.target'));
  return {
    name: typed.text('name'),
    first_day: typed.text('first_day'),
    last_day: typed.text('last_day'),
    goal: measure === undefined ? null : { measure, target },
  };
}

const LENGTH = 27;

function PlanFields({ plan }: { plan?: Plan }) {
  const texts = useMessages().marketingPage;
  const { now, timeZone } = usePlatform();
  const today = dayIn(timeZone, now());
  return (
    <>
      <TextField name="name" required label={texts.name} value={plan?.name} />
      <TextField
        name="first_day"
        type="date"
        label={texts.firstDay}
        value={plan?.first_day ?? today}
      />
      <TextField
        name="last_day"
        type="date"
        label={texts.lastDay}
        value={plan?.last_day ?? later(today, LENGTH)}
      />
      <GoalFields goal={plan?.goal ?? undefined} />
    </>
  );
}

function GoalFields({ goal }: { goal: Schemas['PlanGoal'] | undefined }) {
  const texts = useMessages().marketingPage;
  const [measure, setMeasure] = useState<string>(goal?.measure ?? '');
  return (
    <>
      <SelectField
        name="goal.measure"
        label={texts.goal}
        value={measure}
        choices={[
          ['', texts.noGoal],
          ...MEASURES.map((one) => [one, texts.measures[one]] as const),
        ]}
        onPick={setMeasure}
      />
      {measure !== '' && (
        <TextField name="goal.target" type="number" label={texts.howMany} value={goal?.target} />
      )}
    </>
  );
}
