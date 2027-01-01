import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { parted } from '../../domain/find.ts';
import { isPercent, toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import {
  ChoicesField,
  LongTextField,
  SelectField,
  TextField,
  TickField,
} from '../../parts/form.tsx';
import { Step } from '../../parts/steps.tsx';
import { Note } from '../../ui/page.tsx';
import type { By, Flag, Serve } from './values.ts';
import { nameOf } from './words.ts';

export type Plan = Schemas['FlagTestPlan'];
export const METHODS = [
  'chances',
  'fixed',
  'sequential',
] as const satisfies readonly Schemas['Method'][];
const CORRECTIONS = [
  'none',
  'benjamini_hochberg',
  'bonferroni',
] as const satisfies readonly Schemas['Correction'][];
const WORSE = ['go_back', 'hold'] as const satisfies readonly Schemas['WhenWorse'][];
/** Two weeks, so that each day of the week counts twice. */
const USUAL_DAYS = 14;
const USUAL_VISITORS = 300;

/** Such as `visitor.country`. */
const byOf = (text: string): By => {
  const [kind = '', ...rest] = text.split('.');
  return rest.length === 0
    ? { kind: 'visitor', attribute: kind }
    : { kind, attribute: rest.join('.') };
};

/** The variations that someone can get in one place of a setting. */
export function given(serve: Serve): readonly string[] {
  switch (serve.type) {
    case 'one':
      return [serve.variation];
    case 'split':
      return serve.shares.map(({ variation }) => variation);
    case 'gradual':
      return [serve.from, serve.to];
  }
}

export function readPlan(typed: Typed): Plan {
  const first = typed.text('metric');
  const worse = typed.text('when_worse');
  return {
    name: typed.text('name'),
    hypothesis: typed.text('hypothesis'),
    present: typed.text('present'),
    metrics: [first, ...typed.all('metrics').filter((key) => key !== first)],
    judging: {
      method: METHODS.find((one) => one === typed.text('method')) ?? 'chances',
      sure_at_bps: toBps(typed.text('sure_at')),
      correction: CORRECTIONS.find((one) => one === typed.text('correction')) ?? 'none',
      uses_before: typed.isOn('uses_before'),
    },
    days: Math.min(typed.number('days'), 65_535),
    visitors: Math.max(typed.number('visitors'), 0),
    groups_by: parted(typed.text('groups_by')).map(byOf),
    when_worse: WORSE.find((one) => one === worse) ?? null,
  };
}

/** What the server would only see as 0. */
export const misfitsInPlan = (typed: Typed): string[] =>
  isPercent(typed.text('sure_at')) ? [] : ['sure_at'];

/** Where the server means a field that has another name here. */
export const MARKS = {
  'plan.name': ['name'],
  'plan.hypothesis': ['hypothesis'],
  'plan.present': ['present'],
  'plan.metrics': ['metrics'],
  'plan.judging': ['sure_at'],
  'plan.days': ['days'],
  'plan.visitors': ['visitors'],
  'plan.groups_by': ['groups_by'],
  'plan.when_worse': ['when_worse'],
} as const;

/** Step by step. `readPlan` reads them. */
export function PlanFields({
  flag,
  serve,
  plan,
  children,
}: {
  flag: Flag;
  /** What is tested. */
  serve: Serve;
  plan?: Plan | undefined;
  /** What stands before them in the first step. */
  children?: ReactNode;
}) {
  const { texts, metrics } = useMetrics();
  const { fields } = texts.proposed;
  const own = metrics.filter(({ is_archived, key }) => !is_archived || plan?.metrics.includes(key));
  const choices = own.map(({ key, name }) => [key, name] as const);
  return (
    <>
      <Step at={0}>
        {children}
        <TextField name="name" label={fields.name} value={plan?.name} />
        <LongTextField
          name="hypothesis"
          label={fields.hypothesis}
          hint={texts.hypothesisHint}
          value={plan?.hypothesis}
        />
        <SelectField
          name="present"
          label={fields.present}
          value={plan?.present}
          choices={given(serve).map((key) => [key, nameOf(flag, key)])}
        />
      </Step>
      <Step at={1}>
        <SelectField
          // The one that was chosen can be picked only once the list is there.
          key={`first ${choices.length}`}
          name="metric"
          label={texts.firstMetric}
          value={plan?.metrics[0]}
          choices={choices}
        />
        <ChoicesField
          key={`others ${choices.length}`}
          kind="any"
          name="metrics"
          label={texts.otherMetrics}
          chosen={plan?.metrics.slice(1) ?? []}
          choices={choices}
        />
        <TextField
          name="groups_by"
          label={fields.groups_by}
          hint={texts.groupsHint}
          value={plan?.groups_by.map(({ kind, attribute }) => `${kind}.${attribute}`).join(', ')}
        />
      </Step>
      <Step at={2}>
        <Judging plan={plan} />
        {serve.type === 'gradual' && <WhenWorse plan={plan} />}
      </Step>
    </>
  );
}

/** A new test goes back by itself, unless someone wants it otherwise. */
function WhenWorse({ plan }: { plan: Plan | undefined }) {
  const { fields, words, whenNothing } = useMessages().flagsPage.proposed;
  return (
    <SelectField
      name="when_worse"
      label={fields.when_worse}
      value={plan === undefined ? 'go_back' : (plan.when_worse ?? '')}
      choices={[
        ...WORSE.map((one) => [one, words.when_worse[one]] as const),
        ['', whenNothing.when_worse],
      ]}
    />
  );
}

export function useMetrics() {
  const texts = useMessages().flagsPage;
  const { outcome } = useRead('/api/v1/flags/metrics');
  return { texts, metrics: outcome?.type === 'ok' ? outcome.value.items : [] };
}

const NEW_JUDGING: Plan['judging'] = {
  method: 'chances',
  sure_at_bps: 9_500,
  correction: 'none',
  uses_before: false,
};

function Judging({ plan }: { plan: Plan | undefined }) {
  const texts = useMessages().flagsPage;
  const { fields, words } = texts.proposed;
  const { days, visitors, judging } = plan ?? {
    days: USUAL_DAYS,
    visitors: USUAL_VISITORS,
    judging: NEW_JUDGING,
  };
  return (
    <>
      <TextField name="days" type="number" label={fields.days} hint={texts.daysHint} value={days} />
      <TextField name="visitors" type="number" label={fields.visitors} value={visitors} />
      <SelectField
        name="method"
        label={fields.judging}
        value={judging.method}
        choices={METHODS.map((one) => [one, words.method[one]])}
      />
      <TextField
        name="sure_at"
        type="number"
        label={texts.sureAt}
        value={judging.sure_at_bps / 100}
      />
      <SelectField
        name="correction"
        label={fields.correction}
        value={judging.correction}
        choices={CORRECTIONS.map((one) => [one, words.correction[one]])}
      />
      <TickField name="uses_before" label={fields.uses_before} on={judging.uses_before} />
      <Note>{texts.usesBeforeMeans}</Note>
    </>
  );
}
