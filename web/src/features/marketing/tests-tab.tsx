import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, useWrongIn } from '../../parts/form.tsx';
import { can, type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Opens } from '../../ui/look.tsx';
import { Words } from '../../ui/media.tsx';
import { Alert, Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { HowLong } from './how-long.tsx';
import { type RowForm, Rows } from './rows.tsx';
import { readTest, TestFields } from './test-fields.tsx';

type Test = Schemas['ExperimentInfo'];
type Texts = Messages['testsPage'];

export function TestsTab() {
  const texts = useMessages().testsPage;
  const forms = useForms();
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <Shown reading={useRead('/api/v1/marketing/experiments')}>
        {({ items }) => (
          <Rows
            rows={items}
            idOf={({ experiment_id }) => experiment_id}
            nameOf={({ name }) => name}
            empty={texts.none}
            forms={forms}
          >
            {(test) => <Facts test={test} />}
          </Rows>
        )}
      </Shown>
      <OpenForm label={texts.make}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/marketing/experiments/create"
            read={readTest}
            onDone={close}
            more={cancel}
          >
            <TestFields />
          </ActForm>
        )}
      </OpenForm>
    </Section>
  );
}

type Step = 'howLong' | 'start' | 'goOn' | 'change' | 'pause' | 'decide' | 'stop';

/** The server has the same list, and the last word. */
const STEPS: Readonly<Record<Test['state'], readonly Step[]>> = {
  draft: ['start', 'howLong', 'change', 'stop'],
  running: ['decide', 'pause', 'stop'],
  paused: ['goOn', 'decide', 'stop'],
  decided: [],
  cancelled: [],
};
/** They show visitors something new. */
const NEEDS_APPROVER: readonly Step[] = ['start', 'goOn', 'decide'];

const mayDo = (me: Me | null | undefined, step: Step): boolean =>
  can(me, NEEDS_APPROVER.includes(step) ? 'marketing.approve' : 'marketing.edit');

function useForms(): (test: Test) => readonly RowForm<Test>[] {
  const messages = useMessages();
  const me = useMe();
  const texts = messages.testsPage;
  const labels = { ...texts, change: messages.marketingPage.change };
  return ({ state }) =>
    STEPS[state]
      .filter((step) => mayDo(me, step))
      .map((step) => ({ label: labels[step], show: FORMS[step] }));
}

const idOf = ({ experiment_id, version }: Test) => ({ experiment_id, version });

type Show = RowForm<Test>['show'];
const FORMS: Readonly<Record<Step, Show>> = {
  howLong: (test, close) => <HowLong test={test} close={close} />,
  start: (test, close, cancel) => <StartIt test={test} close={close} cancel={cancel} />,
  goOn: (test, close, cancel) => <StartIt test={test} close={close} cancel={cancel} />,
  change: (test, close, cancel) => <ChangeIt test={test} close={close} cancel={cancel} />,
  pause: (test, close, cancel) => <PauseIt test={test} close={close} cancel={cancel} />,
  decide: (test, close, cancel) => <DecideIt test={test} close={close} cancel={cancel} />,
  stop: (test, close, cancel) => <StopIt test={test} close={close} cancel={cancel} />,
};

interface Doing {
  readonly test: Test;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

function StartIt({ test, close, cancel }: Doing) {
  const texts = useMessages().testsPage;
  return (
    <ActForm
      path="/api/v1/marketing/experiments/start"
      submit={test.state === 'paused' ? texts.goOn : texts.start}
      read={() => idOf(test)}
      onDone={close}
      more={cancel}
    >
      <p>{texts.starts}</p>
      <WordsOf test={test} />
      <SlotTaken />
    </ActForm>
  );
}

/** The form shows no part, so it says here that this one has a test already. */
function SlotTaken() {
  const texts = useMessages().testsPage;
  return useWrongIn('slot') === undefined ? null : <Alert>{texts.taken}</Alert>;
}

function ChangeIt({ test, close, cancel }: Doing) {
  return (
    <ActForm
      path="/api/v1/marketing/experiments/change"
      read={(typed) => ({ ...readTest(typed), ...idOf(test) })}
      onDone={close}
      more={cancel}
    >
      <TestFields test={test} />
    </ActForm>
  );
}

function PauseIt({ test, close, cancel }: Doing) {
  const texts = useMessages().testsPage;
  return (
    <ActForm
      path="/api/v1/marketing/experiments/pause"
      submit={texts.pause}
      read={() => idOf(test)}
      onDone={close}
      more={cancel}
    >
      <p>{texts.pauses}</p>
    </ActForm>
  );
}

function StopIt({ test, close, cancel }: Doing) {
  const texts = useMessages().testsPage;
  return (
    <ActForm
      path="/api/v1/marketing/experiments/cancel"
      submit={texts.stop}
      read={() => idOf(test)}
      onDone={close}
      more={cancel}
    >
      <p>{texts.stops}</p>
    </ActForm>
  );
}

function DecideIt({ test, close, cancel }: Doing) {
  const texts = useMessages().testsPage;
  const said = useVerdict(test);
  const front = inFront(test.verdict)?.version_id;
  return (
    <ActForm
      path="/api/v1/marketing/experiments/decide"
      submit={texts.decide}
      read={(typed) => ({ ...idOf(test), winner_id: typed.text('winner_id') })}
      onDone={close}
      more={cancel}
    >
      <p>{said}</p>
      <ChoicesField
        kind="one"
        name="winner_id"
        label={texts.winner}
        chosen={[front ?? test.versions[0]?.version_id ?? '']}
        choices={test.versions.map(({ version_id, name }) => [version_id, name])}
      />
      <WordsOf test={test} />
      <p>{texts.decides}</p>
    </ActForm>
  );
}

function inFront(verdict: Test['verdict']): Schemas['VersionChance'] | undefined {
  if (verdict?.says === 'winner') {
    return verdict.chance;
  }
  return verdict?.says === 'leaning'
    ? verdict.chances.toSorted((one, other) => other.best_bps - one.best_bps)[0]
    : undefined;
}

function usePercent(): (part: number) => string {
  const format = new Intl.NumberFormat(useLanguage(), {
    style: 'percent',
    maximumFractionDigits: 1,
  });
  return (part) => format.format(part);
}

/** What the counts say, in one sentence. Missing before the first start. */
function useVerdict({ verdict, versions, state, winner_id }: Test): string | undefined {
  const texts = useMessages().testsPage;
  const language = useLanguage();
  const percent = usePercent();
  const nameOf = (id: string | null | undefined): string =>
    versions.find(({ version_id }) => version_id === id)?.name ?? '';
  if (state === 'decided') {
    return texts.decided(nameOf(winner_id));
  }
  if (state === 'cancelled') {
    return texts.stopped;
  }
  const front = inFront(verdict);
  if (front !== undefined) {
    const say = verdict?.says === 'winner' ? texts.found : texts.leaning;
    return say(nameOf(front.version_id), chanceIn(front.best_bps, texts, percent));
  }
  return withoutFront(verdict, texts, language);
}

/** Counts never make anything certain, so no chance is rounded up to all of it. */
const SURE = 9990;

const chanceIn = (bps: number, texts: Texts, percent: (part: number) => string): string =>
  bps > SURE ? texts.over(percent(SURE / 10_000)) : texts.about(percent(bps / 10_000));

function withoutFront(
  verdict: Test['verdict'],
  texts: Texts,
  language: string,
): string | undefined {
  if (verdict?.says === 'too_early') {
    const { more_visitors_needed: visitors, more_days_needed: days } = verdict;
    return texts.tooEarly(visitors, visitors.toLocaleString(language), days);
  }
  return verdict?.says === 'no_real_difference' ? texts.noDifference : undefined;
}

/** Where the shares move, or will. */
const MOVING: readonly Test['state'][] = ['draft', 'running'];

function Facts({ test }: { test: Test }) {
  const texts = useMessages().testsPage;
  const language = useLanguage();
  const percent = usePercent();
  const said = useVerdict(test);
  const number = (count: number) => count.toLocaleString(language);
  return (
    <>
      <strong>{test.name}</strong>
      <Note>{[texts.states[test.state], test.slot, texts.goals[test.goal]].join(' · ')}</Note>
      {said !== undefined && <p>{said}</p>}
      {test.moves && MOVING.includes(test.state) && <Note>{texts.moving}</Note>}
      <WordsOf test={test} />
      <Table
        heads={[texts.version, texts.shareShort, texts.seen, texts.reached, texts.rate]}
        rows={test.versions.map(({ version_id, name, share_bps, seen, goals }) => ({
          id: version_id,
          cells: [
            name,
            percent(share_bps / 10_000),
            number(seen),
            number(goals),
            seen === 0 ? '–' : percent(goals / seen),
          ],
        }))}
      />
    </>
  );
}

/** What each version says to visitors. */
function WordsOf({ test: { versions } }: { test: Test }) {
  const texts = useMessages().testsPage;
  return (
    <Opens title={texts.words}>
      {() =>
        versions.map(({ version_id, name, content: { heading, text, button, link } }) => {
          const words = [heading, text, button, link].filter(Boolean).join('\n');
          return (
            <div key={version_id}>
              <strong>{name}</strong>
              {words === '' ? <Note>{texts.ownWords}</Note> : <Words>{words}</Words>}
            </div>
          );
        })
      }
    </Opens>
  );
}
