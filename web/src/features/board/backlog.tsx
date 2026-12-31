import { useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { lengthText } from '../../domain/hours.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { Button, Note, Section, Stack } from '../../ui/page.tsx';
import { SortedItem, SortedList, SortedTitle } from '../../ui/sorted.tsx';
import { DayForm } from './day-form.tsx';
import { moveOf, useTaskFacts } from './facts.ts';
import { Filters, type InStudio } from './filters.tsx';
import { NOBODY, pickedOf } from './picked.ts';
import type { Task } from './place.ts';
import { atTop, down, GROUPS, groupOf, onto, sorted, type Step, up } from './sorting.ts';

interface OwnList {
  readonly id: string;
  readonly name: string;
  readonly tasks: readonly Task[];
}

/** The tasks by who does them: the reader first, and what nobody has yet last. */
function listsOf(tasks: readonly Task[], me: string, nobody: string): readonly OwnList[] {
  const lists = new Map<string, OwnList>();
  for (const task of tasks) {
    const id = task.plan.person_id ?? NOBODY;
    const name = id === NOBODY ? nobody : (task.person ?? id);
    lists.set(id, { id, name, tasks: [...(lists.get(id)?.tasks ?? []), task] });
  }
  const rank = ({ id }: OwnList): number => (id === me ? 0 : id === NOBODY ? 2 : 1);
  return [...lists.values()].toSorted(
    (one, other) => rank(one) - rank(other) || one.name.localeCompare(other.name),
  );
}

/** What is worth doing, but not planned yet: a list for each person, the most urgent first. */
export function Backlog(facts: InStudio) {
  const texts = useMessages().boardPage;
  const { board, place, whose, me } = facts;
  const tasks = pickedOf(board.tasks, place, whose).filter(({ state }) => state === 'backlog');
  const [dragged, setDragged] = useState<string | null>(null);
  const acting = useAct('/api/v1/tasks/move');
  const step = (task: Task, to: Step | null) => {
    if (to !== null && !acting.busy) {
      void acting.act(moveOf(task, to));
    }
  };
  return (
    <>
      <Stack>
        <Filters {...facts} state="backlog" />
      </Stack>
      <Failed failure={acting.failure} />
      {tasks.length === 0 ? <Note>{texts.noBacklog}</Note> : <Note>{texts.howToSort}</Note>}
      {listsOf(tasks, me, texts.nobody).map((list) => (
        <OneList
          key={list.id}
          {...facts}
          list={list}
          step={step}
          dragged={dragged}
          onDrag={setDragged}
          isBusy={acting.busy}
        />
      ))}
    </>
  );
}

interface Steps {
  /** The task that someone holds now. */
  readonly dragged: string | null;
  readonly onDrag: (id: string | null) => void;
  readonly step: (task: Task, to: Step | null) => void;
  readonly isBusy: boolean;
}

function OneList({ list: { name, tasks }, ...facts }: InStudio & Steps & { list: OwnList }) {
  const texts = useMessages().boardPage;
  const { step, isBusy, dragged, onDrag } = facts;
  const minutes = tasks.reduce((sum, { planned_minutes: planned }) => sum + (planned ?? 0), 0);
  const all = sorted(tasks);
  // Only one of this list, and only where that changes something.
  const held = all.find(({ task_id }) => task_id === dragged);
  const dropOf = (to: (task: Task) => Step | null) => {
    const there = held === undefined ? null : to(held);
    return held === undefined || there === null
      ? null
      : () => {
          step(held, there);
        };
  };
  // One list with the names of the groups in it, so that a task that goes from one to the next stays
  // the same part of the page, and the keyboard stays on its button.
  return (
    <Section
      title={[name, texts.tasks(tasks.length), minutes > 0 && lengthText(minutes)]
        .filter((one) => one !== false)
        .join(' · ')}
    >
      <SortedList>
        {GROUPS.flatMap((group) => {
          const own = all.filter((task) => groupOf(task) === group);
          return own.length === 0
            ? []
            : [
                <SortedTitle key={group} onDrop={dropOf((one) => atTop(all, one, group))}>
                  {group === 'carried' ? texts.carriedOver : texts.priorities[group]}
                </SortedTitle>,
                ...own.map((task) => (
                  <SortedItem
                    key={task.task_id}
                    id={task.task_id}
                    isBusy={isBusy}
                    onDrag={onDrag}
                    onDrop={dropOf((one) => onto(one, task))}
                    actions={<Actions {...facts} task={task} all={all} />}
                  >
                    <Waiting {...facts} task={task} />
                  </SortedItem>
                )),
              ];
        })}
      </SortedList>
    </Section>
  );
}

function Waiting({ board, zone, openTask, task }: InStudio & { task: Task }) {
  const [, ...lines] = useTaskFacts(board, zone)(task).lines;
  const { title } = task.plan;
  return (
    <>
      <Button
        plain
        onPress={() => {
          openTask(task.task_id);
        }}
      >
        {title}
      </Button>
      {lines.length > 0 && <Note>{lines.join(' · ')}</Note>}
    </>
  );
}

function Actions({
  board,
  task,
  all,
  step,
  isBusy,
}: InStudio & Pick<Steps, 'step' | 'isBusy'> & { task: Task; all: readonly Task[] }) {
  const texts = useMessages().boardPage;
  const { title } = task.plan;
  return (
    <>
      {(['up', 'down'] as const).map((way) => {
        const to = (way === 'up' ? up : down)(all, task);
        return (
          <Button
            key={way}
            quiet
            busy={isBusy}
            off={to === null}
            said={`${texts[way]}: ${title}`}
            onPress={() => {
              step(task, to);
            }}
          >
            {texts[way]}
          </Button>
        );
      })}
      <OpenForm label={texts.planIt} said={`${texts.planIt}: ${title}`}>
        {(close, cancel) => <DayForm board={board} task={task} onDone={close} cancel={cancel} />}
      </OpenForm>
    </>
  );
}
