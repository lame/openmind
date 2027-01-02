import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { useKept } from '../../parts/kept.tsx';
import { can, useMe } from '../../parts/me.ts';
import { StartForm } from '../../parts/started.tsx';
import { AnyStep, type Steps } from '../../parts/steps.tsx';
import { Badge, Item, List, Note, Section } from '../../ui/page.tsx';
import type { Place } from './steps-form.tsx';
import { given, MARKS, misfitsInPlan, PlanFields, readPlan, useMetrics } from './test-plan.tsx';
import { TestResults } from './test-results.tsx';
import type { Flag, Serve } from './values.ts';
import { nameOf, useWords } from './words.ts';

export type Test = Schemas['FlagTestInfo'];

interface Tested {
  /** Empty for what everyone else gets. */
  readonly id: string;
  readonly name: string;
  readonly serve: Serve;
}

/** What gives more than one variation here, so that they can be compared. */
function useTested({ flag, environment }: Place): readonly Tested[] {
  const texts = useMessages().flagsPage;
  const { rules, otherwise } = flag[environment].setting;
  return [
    { id: '', name: texts.proposed.fields.otherwise, serve: otherwise },
    ...rules.map(({ id, name, serve }, at) => ({ id, name: name || texts.rule(at + 1), serve })),
  ].filter(({ serve }) => serve.type !== 'one');
}

/** Tests that compare what the flag gives, by what visitors did. */
export function FlagTests({ place }: { place: Place }) {
  const { flag, environment } = place;
  const texts = useMessages().flagsPage;
  const { outcome } = useRead('/api/v1/flags/tests', { key: flag.key });
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  const here = all.filter((test) => test.environment === environment);
  const makes = can(useMe(), 'marketing.edit') && flag.state !== 'archived';
  return (
    <Section title={texts.tests}>
      <Note>{texts.testsMean}</Note>
      <List>
        {here.map((test) => (
          <Item key={test.flag_test_id} actions={<TestActions test={test} place={place} />}>
            <TestWords test={test} flag={flag} />
          </Item>
        ))}
      </List>
      {makes && <NewTest place={place} />}
    </Section>
  );
}

/** A button for a new test, or what is missing for one. */
function NewTest({ place }: { place: Place }) {
  const texts = useMessages().flagsPage;
  const tested = useTested(place);
  if (tested.length === 0) {
    return <Note>{texts.nothingToTest}</Note>;
  }
  if (!place.flag.for_sites) {
    return <Note>{texts.testNeedsSites}</Note>;
  }
  return (
    <StartForm
      label={texts.makeTest}
      procedure="flag_test"
      about={place.flag.key}
      titles={texts.testSteps}
    >
      {(steps, close, cancel) => (
        <MakeTest place={place} tested={tested} steps={steps} close={close} cancel={cancel} />
      )}
    </StartForm>
  );
}

function TestWords({ test, flag }: { test: Test; flag: Flag }) {
  const { texts, moment } = useWords(flag);
  const { plan, state, why_ended, worse_metric, started_at, ended_at } = test;
  return (
    <>
      <strong>{plan.name}</strong>{' '}
      <Badge {...(state === 'running' && { look: 'good' })}>{texts.testStates[state]}</Badge>
      <Note>
        {[
          typeof started_at === 'string'
            ? `${texts.proposed.fields.from} ${moment(started_at)}`
            : '',
          typeof ended_at === 'string' ? `${texts.proposed.fields.until} ${moment(ended_at)}` : '',
          why_ended ? texts.whyEnded[why_ended] : '',
          worse_metric ?? '',
        ]
          .filter(Boolean)
          .join(' · ')}
      </Note>
      {plan.hypothesis !== '' && <p>{plan.hypothesis}</p>}
    </>
  );
}

interface Opened {
  readonly place: Place;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

function MakeTest({
  place,
  tested,
  steps,
  close,
  cancel,
}: Opened & { tested: readonly Tested[]; steps: Steps }) {
  const { texts, metrics } = useMetrics();
  const { flag, environment } = place;
  const [id, setId] = useState(useKept('rule_id')?.[0] ?? tested[0]?.id ?? '');
  const picked = tested.find((one) => one.id === id) ?? tested[0];
  if (picked === undefined || metrics.length === 0) {
    return (
      <>
        <p>
          {texts.noMetrics} <Link to="/marketing/metrics">{texts.metrics}</Link>
        </p>
        {cancel}
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/flags/tests/create"
      steps={steps}
      marks={MARKS}
      wholes={['days', 'visitors']}
      misfits={misfitsInPlan}
      read={(typed) => ({
        key: flag.key,
        environment,
        rule_id: picked.id || null,
        plan: readPlan(typed),
      })}
      onDone={close}
      more={cancel}
    >
      <PlanFields flag={flag} serve={picked.serve}>
        <SelectField
          name="rule_id"
          label={texts.whatIsTested}
          value={picked.id}
          choices={tested.map((one) => [one.id, one.name])}
          onPick={setId}
        />
      </PlanFields>
    </ActForm>
  );
}

function TestActions({ test, place }: { test: Test; place: Place }) {
  const texts = useMessages().flagsPage;
  const makes = can(useMe(), 'marketing.edit');
  const { state, plan, flag_test_id } = test;
  const said = (label: string): string => `${label}: ${plan.name}`;
  const isDraft = state === 'draft';
  return (
    <>
      {(state === 'running' || state === 'ended') && (
        <OpenForm label={texts.results} said={said(texts.results)} title={plan.name} isShow>
          {(_, close) => (
            <>
              <TestResults test={test} flag={place.flag} />
              {close}
            </>
          )}
        </OpenForm>
      )}
      {makes && isDraft && (
        <>
          <OpenForm label={texts.start} said={said(texts.start)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/flags/tests/start"
                version={test.version}
                submit={texts.start}
                read={(_, version) => ({ flag_test_id, version })}
                onDone={close}
                more={cancel}
              >
                <p>{texts.starts}</p>
              </ActForm>
            )}
          </OpenForm>
          <ChangeTest test={test} place={place} />
        </>
      )}
      {makes && (isDraft || state === 'running') && <StopTest test={test} place={place} />}
    </>
  );
}

const servedTo = (test: Test, { flag, environment }: Place): Serve => {
  const { rules, otherwise } = flag[environment].setting;
  return rules.find(({ id }) => id === test.rule_id)?.serve ?? otherwise;
};

function ChangeTest({ test, place }: { test: Test; place: Place }) {
  const texts = useMessages().flagsPage;
  return (
    <OpenForm label={texts.change} said={`${texts.change}: ${test.plan.name}`}>
      {(close, cancel) => (
        <AnyStep titles={texts.testSteps}>
          {(steps) => (
            <ActForm
              path="/api/v1/flags/tests/change"
              version={test.version}
              steps={steps}
              marks={MARKS}
              wholes={['days', 'visitors']}
              misfits={misfitsInPlan}
              read={(typed, version) => ({
                flag_test_id: test.flag_test_id,
                plan: readPlan(typed),
                version,
              })}
              onDone={close}
              more={cancel}
            >
              <PlanFields flag={place.flag} serve={servedTo(test, place)} plan={test.plan} />
            </ActForm>
          )}
        </AnyStep>
      )}
    </OpenForm>
  );
}

/** Ends it, and may give everyone the better one at once. */
function StopTest({ test, place }: { test: Test; place: Place }) {
  const { flag } = place;
  const texts = useMessages().flagsPage;
  const approves = can(useMe(), 'marketing.approve');
  const isRunning = test.state === 'running';
  const mayKeep = isRunning && approves && !(flag.two_people && place.environment === 'live');
  return (
    <OpenForm label={texts.stop} said={`${texts.stop}: ${test.plan.name}`}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/flags/tests/stop"
          version={test.version}
          submit={texts.stop}
          read={(typed, version) => ({
            flag_test_id: test.flag_test_id,
            keep: typed.maybe('keep'),
            version,
          })}
          onDone={close}
          more={cancel}
        >
          <p>{isRunning ? texts.stops : texts.dropsDraft}</p>
          {mayKeep && (
            <SelectField
              name="keep"
              label={texts.proposed.fields.keep}
              choices={[
                ['', texts.proposed.whenNothing.keep],
                ...given(servedTo(test, place)).map((key) => [key, nameOf(flag, key)] as const),
              ]}
            />
          )}
        </ActForm>
      )}
    </OpenForm>
  );
}
