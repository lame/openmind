import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { Shown } from '../../parts/shown.tsx';
import { Share } from '../../ui/figures.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import {
  type Around,
  type FirstVisits,
  goneOf,
  type Shown as OneNumber,
  useNumbers,
} from './facts.ts';
import { Compared, Download, Numbers, ToPeople } from './parts.tsx';

type Retention = Schemas['RetentionReport'];
type Sum = Schemas['RetentionSum'];

/** Who comes back, who joins and who leaves. */
export function StayReport({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  const { count } = useNumbers();
  return (
    <Shown reading={useRead('/api/v1/reports/retention', around.asked)}>
      {(report) => (
        <>
          <Compared days={report} before={report.before} />
          <Sums report={report} around={around} />
          {report.brought.counts.new_clients > 0 && (
            <Note>{texts.broughtClients(count(report.brought.counts.new_clients))}</Note>
          )}
          <Section title={texts.newByService}>
            {report.by_service.length === 0 ? (
              <Note>{texts.nobodyNew}</Note>
            ) : (
              <ByService lines={report.by_service} around={around} />
            )}
          </Section>
          <Download view="stay" days={report} rows={() => fileOf(report, texts)} />
        </>
      )}
    </Shown>
  );
}

function Sums({ report, around }: { report: Retention; around: Around }) {
  const { total: now, before } = report;
  const then = before.sum;
  const { count, percent } = useNumbers();
  const compared = (name: OneNumber['name'], of: (sum: Sum) => number): OneNumber => ({
    name,
    now: count(of(now)),
    before: count(of(then)),
  });
  const { first_visits: visits } = now;
  return (
    <Numbers
      around={around}
      numbers={[
        {
          ...compared('new_clients', (sum) => sum.first_visits.counts.new_clients),
          who: 'new_clients',
        },
        {
          name: 'came_back',
          now: percent(visits.came_back_percent),
          before: percent(then.first_visits.came_back_percent),
          who: 'came_back',
        },
        {
          ...compared('did_not_come_back', (sum) => goneOf(sum.first_visits.counts)),
          who: 'did_not_come_back',
        },
        // For the days before it would say little: most of those 30 days are over by now.
        { name: 'still_open', now: count(visits.counts.still_open), who: 'still_open' },
        { ...compared('members_joined', (sum) => sum.members_joined), who: 'members_joined' },
        { ...compared('members_left', (sum) => sum.members_left), who: 'members_left' },
        compared('members_at_end', (sum) => sum.members_at_end),
        { name: 'pass_ended', now: count(report.passes_ended), who: 'pass_ended' },
      ]}
    />
  );
}

function ByService({ lines, around }: { lines: Retention['by_service']; around: Around }) {
  const texts = useMessages().reportsPage;
  const { count, percent } = useNumbers();
  return (
    <Table
      heads={[texts.service, texts.names.new_clients, texts.names.came_back]}
      rows={lines.map(({ id, name, sum: { counts, came_back_percent: part } }) => ({
        id,
        cells: [
          name,
          <ToPeople key="who" around={around} who="new_clients" of={{ service: id }} name={name}>
            {count(counts.new_clients)}
          </ToPeople>,
          part == null ? texts.none : <Share key="part" percent={part} text={percent(part)} />,
        ],
      }))}
    />
  );
}

function fileOf(report: Retention, texts: Messages['reportsPage']) {
  const visits = ({ counts, came_back_percent }: FirstVisits) => [
    counts.new_clients,
    counts.came_back,
    goneOf(counts),
    counts.still_open,
    came_back_percent,
  ];
  const all = (part: string, sum: Sum) => [
    part,
    '',
    ...visits(sum.first_visits),
    sum.members_joined,
    sum.members_left,
    sum.members_at_end,
  ];
  const { names } = texts;
  return [
    [
      texts.part,
      texts.name,
      names.new_clients,
      names.came_back,
      names.did_not_come_back,
      names.still_open,
      texts.percent(names.came_back),
      names.members_joined,
      names.members_left,
      names.members_at_end,
      names.pass_ended,
    ],
    [...all(texts.allTogether, report.total), report.passes_ended],
    all(texts.theDaysBefore, report.before.sum),
    ...report.by_service.map(({ name, sum }) => [texts.newByService, name, ...visits(sum)]),
  ];
}
