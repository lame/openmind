import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useRead } from '../../api/hooks.ts';
import { csvOf } from '../../domain/csv.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Opens } from '../../ui/look.tsx';
import { Alert, Button, Note, Stack } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import type { Flag } from './values.ts';
import { useWords } from './words.ts';

type Test = Schemas['FlagTestInfo'];
type Found = Schemas['FlagTestFound'];
type Metric = Schemas['MetricInfo'];
type MetricFound = Schemas['MetricFound'];
type Versus = Schemas['Versus'];

/** What came of a test so far, or in the end. */
export function TestResults({ test, flag }: { test: Test; flag: Flag }) {
  const { texts } = useWords(flag);
  const reading = useRead('/api/v1/flags/tests/results', { flag_test_id: test.flag_test_id });
  // How a metric counts says what its numbers are, such as cents, so none is shown before that.
  const metrics = useRead('/api/v1/flags/metrics');
  return (
    <Shown reading={metrics}>
      {({ items }) => (
        <Shown reading={reading}>
          {({ found }) =>
            found ? (
              <Details test={test} flag={flag} found={found} metrics={items} />
            ) : (
              <p>{texts.noResults}</p>
            )
          }
        </Shown>
      )}
    </Shown>
  );
}

function useSays(flag: Flag): (says: Schemas['Says']) => string {
  const { texts, name } = useWords(flag);
  return (says) => {
    switch (says.type) {
      case 'too_early':
        return texts.tooEarly(says.more_visitors_needed, says.more_days_needed);
      case 'shares_wrong':
        return texts.sharesWrong;
      case 'better':
        return texts.better(name(says.variation));
      case 'mixed':
        return texts.mixed(name(says.variation));
      case 'present_is_best':
        return texts.presentIsBest;
      case 'nothing_sure':
        return texts.nothingSure;
    }
  };
}

function Details({
  test,
  flag,
  found,
  metrics,
}: {
  test: Test;
  flag: Flag;
  found: Found;
  metrics: readonly Metric[];
}) {
  const { texts, name } = useWords(flag);
  const language = useLanguage();
  const say = useSays(flag);
  const metricOf = (key: string): Metric | undefined => metrics.find((one) => one.key === key);
  const seen = (all: readonly number[]): string =>
    test.compared
      .map(({ variation }, at) => `${name(variation)}: ${(all[at] ?? 0).toLocaleString(language)}`)
      .join(' · ');
  const kinds = [...new Set(found.groups.map(({ by }) => by))];
  return (
    <Stack>
      <p>
        <strong>{say(found.says)}</strong>
      </p>
      <Note>{`${texts.sawIt(found.days)} ${seen(found.seen)}`}</Note>
      {found.metrics.map((one, at) => (
        <MetricTable
          key={one.key}
          found={one}
          metric={metricOf(one.key)}
          flag={flag}
          test={test}
          isFirst={at === 0}
        />
      ))}
      <Note>{texts.resultsMean}</Note>
      {kinds.map((by) => (
        <Opens key={by} title={texts.groupsOf(by)}>
          {() => (
            <>
              <Note>{texts.groupsMean}</Note>
              {found.groups
                .filter((group) => group.by === by)
                .map((group) => (
                  <div key={group.group}>
                    <strong>{group.group}</strong>
                    <Note>{seen(group.seen)}</Note>
                    {group.metrics.map((one) => (
                      <MetricTable
                        key={one.key}
                        found={one}
                        metric={metricOf(one.key)}
                        flag={flag}
                        test={test}
                      />
                    ))}
                  </div>
                ))}
            </>
          )}
        </Opens>
      ))}
      <TakeAway test={test} />
    </Stack>
  );
}

/** Money comes in cents, and whether something happened as a part of all visitors. */
function useNumber(metric: Metric | undefined): (value: number) => string {
  const language = useLanguage();
  const counting = metric?.measure.counting;
  const isPart = counting?.type === 'happened' || counting?.type === 'steps';
  const isMoney = counting?.type === 'amount' && counting.event === 'order-paid';
  const format = new Intl.NumberFormat(language, {
    ...(isPart && { style: 'percent' }),
    ...(isMoney && { minimumFractionDigits: 2 }),
    maximumFractionDigits: 2,
  });
  return (value) => format.format(isMoney ? value / 100 : value);
}

function MetricTable({
  found,
  metric,
  flag,
  test,
  isFirst = false,
}: {
  found: MetricFound;
  metric: Metric | undefined;
  flag: Flag;
  test: Test;
  isFirst?: boolean;
}) {
  const { texts, name, percent } = useWords(flag);
  const number = useNumber(metric);
  const isByChance = test.plan.judging.method !== 'chances';
  const sureText = ({ is_better, is_worse }: Versus): string => {
    const worse = is_worse ? texts.isWorse : '';
    return is_better ? texts.isBetter : worse;
  };
  const versusCells = (versus: Versus | undefined): readonly string[] => {
    if (versus === undefined) {
      return ['–', '–', '–'];
    }
    const { low, high, lift, better_bps, by_chance } = versus;
    return [
      `${number(low)} … ${number(high)}`,
      typeof lift === 'number' ? percent(Math.round(lift * 10_000)) : '–',
      [isByChance ? (by_chance ?? 1).toFixed(3) : percent(better_bps), sureText(versus)]
        .filter(Boolean)
        .join(' · '),
    ];
  };
  const rows = found.readings.map(({ variation, value }) => ({
    id: variation,
    cells: [
      name(variation),
      typeof value === 'number' ? number(value) : '–',
      ...versusCells(found.versus.find((one) => one.variation === variation)),
    ],
  }));
  return (
    <div>
      <p>
        <strong>{metric?.name ?? found.key}</strong>
        {isFirst && ` (${texts.decides})`}
      </p>
      <Table
        heads={[
          texts.variation,
          texts.value,
          texts.differenceBetween,
          texts.lift,
          isByChance ? texts.byChance : texts.chanceBetter,
        ]}
        rows={rows}
      />
    </div>
  );
}

/** One line for each visitor, for a spreadsheet. */
function TakeAway({ test }: { test: Test }) {
  const texts = useMessages().flagsPage;
  const api = useApi();
  const { saveText } = usePlatform();
  const me = useMe();
  const [state, setState] = useState<'busy' | 'failed'>();
  const { flag_test_id, plan } = test;
  if (!can(me, 'people.view') || !can(me, 'money.view')) {
    return null;
  }

  async function take() {
    setState('busy');
    const lines: Schemas['FlagTestVisitor'][] = [];
    let after: string | null = null;
    do {
      const page: Awaited<ReturnType<typeof read>> = await read(after);
      if (page.type !== 'ok') {
        setState('failed');
        return;
      }
      lines.push(...page.value.items);
      after = page.value.next ?? null;
    } while (after !== null);
    const knows = plan.groups_by.map(({ kind, attribute }) => `${kind}.${attribute}`);
    const heads = ['visitor', 'variation', 'seen_on', ...knows, ...plan.metrics];
    const rows = lines.map((one) => [
      one.visitor,
      one.variation,
      one.seen_on,
      ...knows.map((name) => one.knows[name] ?? ''),
      ...plan.metrics.map((key) => String(one.did[key] ?? '')),
    ]);
    saveText(csvOf([heads, ...rows]), `${test.key}.csv`);
    setState(undefined);
  }
  const read = (after: string | null) =>
    api.read('/api/v1/flags/tests/visitors', {
      flag_test_id,
      ...(after !== null && { after }),
    });
  return (
    <>
      <Button quiet busy={state === 'busy'} onPress={() => void take()}>
        {texts.takeAway}
      </Button>
      <Note>{texts.takeAwayMeans}</Note>
      {state === 'failed' && <Alert>{texts.takeAwayFailed}</Alert>}
    </>
  );
}
