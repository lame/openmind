import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Share } from '../../ui/figures.tsx';
import { Note } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import {
  type Around,
  type AttendanceSum,
  type FirstVisits,
  sessionsOf,
  useNumbers,
  visitsOf,
} from './facts.ts';
import { Download, ToPeople, useSpan } from './parts.tsx';

interface Line {
  readonly id: string;
  readonly name: string;
  readonly taught: AttendanceSum;
  /** Missing where nobody came to them first. */
  readonly brought: FirstVisits | undefined;
}

/** What each instructor taught, and how many of the new clients who came to them first came back. */
export function InstructorsReport({ around }: { around: Around }) {
  const attendance = useRead('/api/v1/reports/attendance', around.asked);
  const retention = useRead('/api/v1/reports/retention', around.asked);
  return (
    <Shown reading={attendance}>
      {({ by_instructor: taught }) => (
        <Shown reading={retention}>
          {({ by_instructor: first }) => (
            <Lines
              around={around}
              lines={taught.map(({ id, name, sum }) => ({
                id,
                name,
                taught: sum,
                brought: first.find((one) => one.id === id)?.sum,
              }))}
            />
          )}
        </Shown>
      )}
    </Shown>
  );
}

function Lines({ lines, around }: { lines: readonly Line[]; around: Around }) {
  const texts = useMessages().reportsPage;
  const span = useSpan();
  return (
    <>
      <h2>{span(around.days)}</h2>
      {lines.length === 0 ? (
        <Note>{texts.noInstructors}</Note>
      ) : (
        <>
          <Note>{texts.instructorsWhy}</Note>
          <Rows lines={lines} around={around} />
          <File lines={lines} around={around} />
        </>
      )}
    </>
  );
}

function Rows({ lines, around }: { lines: readonly Line[]; around: Around }) {
  const texts = useMessages().reportsPage;
  const { count, percent } = useNumbers();
  const share = (part: number | null | undefined) =>
    part == null ? texts.none : <Share percent={part} text={percent(part)} />;
  const { names } = texts;
  return (
    <Table
      heads={[
        texts.instructor,
        texts.sessions,
        texts.visits,
        names.filled,
        names.new_clients,
        names.came_back,
      ]}
      rows={lines.map(({ id, name, taught, brought }) => {
        const to = { around, of: { instructor: id }, name };
        return {
          id,
          cells: [
            name,
            count(sessionsOf(taught.counts)),
            <ToPeople key="visits" {...to} who="visits">
              {count(visitsOf(taught.counts))}
            </ToPeople>,
            share(taught.filled_percent),
            brought === undefined ? (
              count(0)
            ) : (
              <ToPeople key="new" {...to} who="new_clients">
                {count(brought.counts.new_clients)}
              </ToPeople>
            ),
            share(brought?.came_back_percent),
          ],
        };
      })}
    />
  );
}

function File({ lines, around }: { lines: readonly Line[]; around: Around }) {
  const texts = useMessages().reportsPage;
  const { names } = texts;
  return (
    <Download
      view="instructors"
      days={around.days}
      rows={() => [
        [
          texts.instructor,
          names.classes,
          names.class_visits,
          names.private_sessions,
          names.private_visits,
          texts.percent(names.filled),
          names.new_clients,
          names.came_back,
          names.still_open,
          texts.percent(names.came_back),
        ],
        ...lines.map(({ name, taught: { counts, filled_percent }, brought }) => [
          name,
          counts.classes,
          counts.class_visits,
          counts.private_sessions,
          counts.private_visits,
          filled_percent,
          brought?.counts.new_clients ?? 0,
          brought?.counts.came_back ?? 0,
          brought?.counts.still_open ?? 0,
          brought?.came_back_percent,
        ]),
      ]}
    />
  );
}
