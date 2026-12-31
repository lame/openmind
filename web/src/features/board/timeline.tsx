import { useState } from 'react';
import { dayText, dateText, later, weekOf } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Button, Note, Row } from '../../ui/page.tsx';
import { type Line, Lines, type Span } from '../../ui/timeline.tsx';
import { isLate, isOpen } from './facts.ts';
import type { InStudio } from './filters.tsx';
import type { BoardInfo, Project, Task } from './place.ts';

const WEEKS = 12;
/** How far one press goes. */
const STEP = 4;

const DAY = 24 * 60 * 60 * 1000;
const daysFrom = (from: string, day: string): number =>
  Math.round((Date.parse(day) - Date.parse(from)) / DAY);

/** The part of the line that these days fill. With only one of them, it is that day. */
export function spanOf(
  from: string,
  { starts_on, due_on }: { readonly starts_on: string | null; readonly due_on: string | null },
): Span | null {
  const [first, last] = [starts_on ?? due_on, due_on ?? starts_on];
  if (first === null || last === null) {
    return null;
  }
  const all = WEEKS * 7;
  const [begin, end] = [daysFrom(from, first), daysFrom(from, last) + 1];
  return end <= 0 || begin >= all
    ? null
    : { from: Math.max(begin, 0) / all, to: Math.min(end, all) / all };
}

/** Whether a project will not be ready in time as it is planned now. */
export function isOffTrack({ plan }: Project, tasks: readonly Task[], today: string): boolean {
  const ends = plan.due_on;
  const isPast = ends !== null && ends < today;
  return (
    isPast ||
    tasks.some(
      (task) =>
        isLate(task, today) ||
        (isOpen(task) && ends !== null && task.plan.due_on !== null && task.plan.due_on > ends),
    )
  );
}

/** The open projects and their tasks on a line of twelve weeks. */
export function Timeline(facts: InStudio) {
  const { board } = facts;
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const [shift, setShift] = useState(0);
  const [monday = board.today] = weekOf(board.today);
  // A week before this one is there too, so that what has just ended can be seen.
  const from = later(monday, (shift - 1) * 7);
  const until = later(from, WEEKS * 7 - 1);
  const lines = useLines(facts, from);
  const today = daysFrom(from, board.today) + 0.5;
  const short = new Intl.DateTimeFormat(language, {
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });
  if (lines.length === 0) {
    return <Note>{texts.noOpenProjects}</Note>;
  }
  return (
    <>
      <Row>
        <Button
          quiet
          onPress={() => {
            setShift(shift - STEP);
          }}
        >
          {texts.earlierWeeks}
        </Button>
        <Button
          quiet
          onPress={() => {
            setShift(shift + STEP);
          }}
        >
          {texts.laterWeeks}
        </Button>
        <Button
          quiet
          off={shift === 0}
          onPress={() => {
            setShift(0);
          }}
        >
          {texts.today}
        </Button>
        <Note>{texts.span(dateText(from, language), dateText(until, language))}</Note>
      </Row>
      <Lines
        label={texts.views.timeline}
        marks={Array.from({ length: WEEKS }, (_, week) => [
          week / WEEKS,
          short.format(new Date(later(from, week * 7))),
        ])}
        now={today > 0 && today < WEEKS * 7 ? today / (WEEKS * 7) : null}
        lines={lines}
      />
      <Note>{texts.timelineWhy}</Note>
    </>
  );
}

const byDue = (one: Task, other: Task): number =>
  (one.plan.due_on ?? '9').localeCompare(other.plan.due_on ?? '9');

const tasksOf = ({ tasks }: BoardInfo, { project_id }: Project): readonly Task[] =>
  tasks
    .filter(({ plan, state }) => plan.project_id === project_id && state !== 'cancelled')
    .toSorted(byDue);

function useLines({ board, go, openTask }: InStudio, from: string): readonly Line[] {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const daysOf = ({ starts_on, due_on }: Pick<Task['plan'], 'starts_on' | 'due_on'>): string => {
    const [start, due] = [starts_on, due_on].map((day) =>
      day === null ? null : dayText(day, language),
    );
    if (start != null && due != null) {
      return start === due ? due : texts.span(start, due);
    }
    return start != null ? texts.from(start) : due != null ? texts.due(due) : texts.noDay;
  };
  const taskLine = (task: Task): Line => {
    const late = isLate(task, board.today);
    return {
      id: task.task_id,
      name: (
        <>
          <Button
            plain
            onPress={() => {
              openTask(task.task_id);
            }}
          >
            {task.plan.title}
          </Button>
          <Note>
            {[isOpen(task) ? (task.person ?? texts.nobody) : texts.states.done, daysOf(task.plan)]
              .concat(late ? [texts.isLate] : [])
              .join(' · ')}
          </Note>
        </>
      ),
      bar: spanOf(from, task.plan),
      look: late ? 'late' : isOpen(task) ? 'part' : 'done',
    };
  };
  return board.projects
    .filter(({ plan }) => plan.state === 'open')
    .flatMap((project) => {
      const tasks = tasksOf(board, project);
      const isOff = isOffTrack(project, tasks, board.today);
      const { project_id: id, plan } = project;
      const name = (
        <>
          <Button
            plain
            onPress={() => {
              go({ view: 'projects' });
            }}
          >
            {plan.name}
          </Button>
          <Note>
            {[texts.progress(project.tasks_done, project.tasks), daysOf(plan)].join(' · ')}
          </Note>
          {isOff && <Note urgent>{texts.offTrack}</Note>}
        </>
      );
      const line: Line = {
        id,
        name,
        bar: spanOf(from, plan),
        look: isOff ? 'late' : 'whole',
      };
      return [line, ...tasks.map(taskLine)];
    });
}
