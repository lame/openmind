import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { later, timeText } from '../../domain/days.ts';
import { monthText } from '../../domain/months.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { Shown } from '../../parts/shown.tsx';
import { Share } from '../../ui/figures.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import {
  type Around,
  type AttendanceSum,
  type Counts,
  sessionsOf,
  type Shown as OneNumber,
  useNumbers,
  visitsOf,
} from './facts.ts';
import { Compared, Download, Numbers, ToPeople } from './parts.tsx';

type Attendance = Schemas['AttendanceReport'];

/** How many came, to what, and when. */
export function AttendanceReport({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  const { count } = useNumbers();
  const names = useTimes();
  return (
    <Shown reading={useRead('/api/v1/reports/attendance', around.asked)}>
      {(report) => (
        <>
          <Compared days={around.days} before={report.before} />
          <Sums report={report} around={around} />
          {report.brought.visits > 0 && (
            <Note>{texts.broughtVisits(count(report.brought.visits))}</Note>
          )}
          {report.by_service.length === 0 ? (
            <Note>{texts.nothing}</Note>
          ) : (
            <Parts report={report} around={around} />
          )}
          <Download
            view="attendance"
            days={around.days}
            rows={() => fileOf(report, texts, names)}
          />
        </>
      )}
    </Shown>
  );
}

/** Those that are often nought are left out then. */
const IF_ANY: readonly OneNumber['name'][] = [
  'private_sessions',
  'private_visits',
  'not_marked',
  'called_off',
];

function Sums({ report: { total, before }, around }: { report: Attendance; around: Around }) {
  const { count, percent } = useNumbers();
  const [now, then] = [total.counts, before.sum.counts];
  const one = (name: Exclude<keyof Counts, 'places'>, who?: OneNumber['who']): OneNumber[] =>
    IF_ANY.includes(name) && now[name] + then[name] === 0
      ? []
      : [
          {
            name,
            now: count(now[name]),
            before: count(then[name]),
            ...(who !== undefined && { who }),
          },
        ];
  const filled: OneNumber = {
    name: 'filled',
    now: percent(total.filled_percent),
    before: percent(before.sum.filled_percent),
  };
  return (
    <Numbers
      around={around}
      numbers={[
        ...one('classes'),
        ...one('class_visits', 'visits'),
        filled,
        ...one('private_sessions'),
        ...one('private_visits', 'visits'),
        ...one('no_shows', 'no_shows'),
        ...one('late_cancels', 'late_cancels'),
        ...one('called_off'),
        ...one('not_marked'),
      ]}
    />
  );
}

/** The names of times and months. */
function useTimes() {
  const language = useLanguage();
  // This day was a Monday.
  const weekday = (place: number): string =>
    new Intl.DateTimeFormat(language, { weekday: 'long', timeZone: 'UTC' }).format(
      new Date(`${later('2024-01-01', place)}T00:00:00Z`),
    );
  return {
    timeOf: ({ weekday: place, time }: Schemas['AttendanceAt']): string =>
      `${weekday(place)}, ${timeText(time, language)}`,
    monthOf: ({ month }: Schemas['AttendanceInMonth']): string => monthText(month, language),
  };
}

function Parts({ report, around }: { report: Attendance; around: Around }) {
  const texts = useMessages().reportsPage;
  const { count, percent } = useNumbers();
  const { timeOf, monthOf } = useTimes();
  const heads = [texts.sessions, texts.visits, texts.names.filled];
  const filled = ({ filled_percent: part }: AttendanceSum) =>
    part == null ? '' : <Share percent={part} text={percent(part)} />;
  const cells = (sum: AttendanceSum) => [
    count(sessionsOf(sum.counts)),
    count(visitsOf(sum.counts)),
    filled(sum),
  ];
  return (
    <>
      <Section title={texts.byService}>
        <Table
          heads={[texts.service, ...heads]}
          rows={report.by_service.map(({ id, name, sum }) => ({
            id,
            cells: [
              name,
              count(sessionsOf(sum.counts)),
              <ToPeople key="who" around={around} who="visits" of={{ service: id }} name={name}>
                {count(visitsOf(sum.counts))}
              </ToPeople>,
              filled(sum),
            ],
          }))}
        />
      </Section>
      {report.by_time.length > 0 && (
        <Section title={texts.byTime}>
          <Note>{texts.byTimeWhy}</Note>
          <Table
            heads={[texts.time, ...heads]}
            rows={report.by_time.map((line) => ({
              id: `${String(line.weekday)} ${line.time}`,
              cells: [timeOf(line), ...cells(line.sum)],
            }))}
          />
        </Section>
      )}
      {report.by_month.length > 1 && (
        <Section title={texts.byMonth}>
          <Table
            heads={[texts.month, ...heads]}
            rows={report.by_month.map((line) => ({
              id: line.month,
              cells: [monthOf(line), ...cells(line.sum)],
            }))}
          />
        </Section>
      )}
    </>
  );
}

const IN_FILE = [
  'classes',
  'class_visits',
  'private_sessions',
  'private_visits',
  'no_shows',
  'late_cancels',
  'called_off',
  'not_marked',
] as const;

function fileOf(
  report: Attendance,
  texts: Messages['reportsPage'],
  { timeOf, monthOf }: ReturnType<typeof useTimes>,
) {
  const line = (part: string, name: string, { counts, filled_percent }: AttendanceSum) => [
    part,
    name,
    ...IN_FILE.map((one) => counts[one]),
    filled_percent,
  ];
  return [
    [
      texts.part,
      texts.name,
      ...IN_FILE.map((one) => texts.names[one]),
      texts.percent(texts.names.filled),
    ],
    line(texts.allTogether, '', report.total),
    line(texts.theDaysBefore, '', report.before.sum),
    ...report.by_service.map(({ name, sum }) => line(texts.byService, name, sum)),
    ...report.by_time.map((one) => line(texts.byTime, timeOf(one), one.sum)),
    ...report.by_month.map((one) => line(texts.byMonth, monthOf(one), one.sum)),
  ];
}
