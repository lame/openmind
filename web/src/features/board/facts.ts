import type { Schemas } from '../../api/client.ts';
import { dateText, dayIn } from '../../domain/days.ts';
import { lengthText } from '../../domain/hours.ts';
import { putBefore } from '../../domain/order.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import type { BoardCard, Place } from '../../ui/board.tsx';
import type { Choice } from '../../ui/field.tsx';
import type { BoardInfo, Task } from './place.ts';

export const COLUMNS = ['todo', 'in_progress', 'in_review', 'done'] as const;
export type Column = (typeof COLUMNS)[number];
/** In place of the id, for tasks in no row. */
export const NO_ROW = '';

export const isOpen = ({ state }: Task): boolean => state !== 'done' && state !== 'cancelled';

/** The names to choose from. One that was chosen and has gone since is there too. */
export function choicesOf(
  items: readonly Choice[],
  chosen: string | null,
  { none, gone }: { readonly none: string; readonly gone: string },
): Choice[] {
  const isGone = chosen !== null && !items.some(([id]) => id === chosen);
  return [['', none], ...items, ...(isGone ? [[chosen, gone] as const] : [])];
}

export const peopleOf = ({ people }: BoardInfo): Choice[] =>
  people.map(({ person_id, name }) => [person_id, name]);
export const lanesOf = ({ lanes }: BoardInfo): Choice[] =>
  lanes.map(({ task_lane_id, name }) => [task_lane_id, name]);
export const projectsOf = ({ projects }: BoardInfo, chosen?: string | null): Choice[] =>
  projects
    .filter(({ project_id, plan }) => plan.state === 'open' || project_id === chosen)
    .map(({ project_id, plan }) => [project_id, plan.name]);

/** The day a task was due, where that has passed. */
export const isLate = (task: Task, today: string): boolean =>
  isOpen(task) && task.plan.due_on !== null && task.plan.due_on < today;

const said = (facts: readonly (string | false | undefined)[]): string[] =>
  facts.filter((one) => typeof one === 'string' && one !== '').map(String);

const nameOf = (choices: readonly Choice[], id: string | null): string | undefined =>
  choices.find(([one]) => one === id)?.[1];

/** How long a task took so far, and how long it should. */
function timeOf(
  {
    planned_minutes: planned,
    spent_minutes: spent,
  }: Pick<Task, 'planned_minutes' | 'spent_minutes'>,
  texts: Messages['boardPage'],
): string {
  const should = planned == null ? null : lengthText(planned);
  if (spent === 0) {
    return should ?? '';
  }
  const did = lengthText(spent);
  return should === null ? texts.spent(did) : texts.spentOf(did, should);
}

/** When a task is due. A day that has passed is said elsewhere, because it is urgent. */
function useDue(today: string): (task: Task) => { readonly due?: string; readonly soon?: string } {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  return (task) => {
    const { due_on } = task.plan;
    if (due_on === null) {
      return {};
    }
    const day = dateText(due_on, language);
    if (isLate(task, today)) {
      return { soon: texts.late(day) };
    }
    return isOpen(task) && due_on === today ? { soon: texts.dueToday } : { due: texts.due(day) };
  };
}

/** What a card says under its title. */
export function useTaskFacts(
  board: BoardInfo,
  zone: string,
): (task: Task) => Pick<BoardCard, 'lines' | 'urgent'> {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const dueOf = useDue(board.today);
  /** That someone has to look at it, or since when it waits for that. */
  const lookOf = ({ state, plan, review_since: since }: Task): string | false =>
    state === 'in_review' && since != null
      ? texts.waitsSince(dateText(dayIn(zone, new Date(since)), language))
      : plan.review === 'needed' && texts.needsLook;
  const small = (task: Task, isStill: boolean): string =>
    said([
      timeOf(task, texts),
      task.comments > 0 && texts.comments(task.comments),
      isStill && lookOf(task),
      isStill && task.carried_from != null && texts.carriedOver,
    ]).join(' · ');
  return (task) => {
    const { person_id, project_id, priority } = task.plan;
    const { due, soon } = dueOf(task);
    const isStill = isOpen(task);
    const urgent = said([soon, isStill && priority === 'high' && texts.highNow]);
    return {
      lines: said([
        person_id === null ? texts.nobody : (task.person ?? texts.gone),
        nameOf(projectsOf(board, project_id), project_id),
        due,
        small(task, isStill),
      ]),
      urgent: urgent.length === 0 ? undefined : urgent.join(' · '),
    };
  };
}

/** The tasks as they will be once one has been moved, for until the server says so itself. */
export function moved(
  tasks: readonly Task[],
  id: string,
  { column, row, before }: Place & { readonly column: Column },
): readonly Task[] {
  const task = tasks.find(({ task_id }) => task_id === id);
  if (task === undefined) {
    return tasks;
  }
  const there = {
    ...task,
    state: column,
    plan: { ...task.plan, task_lane_id: row === NO_ROW ? null : row },
  };
  return putBefore(
    tasks.filter((one) => one !== task),
    there,
    ({ task_id }) => task_id === before,
  );
}

/** A task as it is, to be moved. It keeps all that is not said to change, but goes to the end. */
export const moveOf = (
  { task_id, version, state, plan }: Task,
  more: Partial<Schemas['MoveTask']>,
): Schemas['MoveTask'] => ({
  task_id,
  version,
  state,
  task_lane_id: plan.task_lane_id,
  before: null,
  days: null,
  priority: null,
  comment: '',
  ...more,
});

const EARLIER: readonly Schemas['TaskState'][] = ['backlog', 'todo', 'in_progress'];

/** Whoever asked for a look has to know why the task comes back. */
export const needsReason = (from: Schemas['TaskState'], to: Schemas['TaskState']): boolean =>
  from === 'in_review' && EARLIER.includes(to);

/** What comes after the task in its column, for a change that leaves it where it stands. */
export function afterOf({ tasks }: BoardInfo, { task_id, state }: Task): string | null {
  const column = tasks.filter((one) => one.state === state);
  const at = column.findIndex((one) => one.task_id === task_id);
  return at === -1 ? null : (column[at + 1]?.task_id ?? null);
}

/** One place up or down among the tasks of a list, each in its own column. `null` at its end. */
export function stepsIn(
  board: BoardInfo,
  tasks: readonly Task[],
  task: Task,
): Readonly<Record<'up' | 'down', Pick<Schemas['MoveTask'], 'before'> | null>> {
  const own = tasks.filter(({ state }) => state === task.state);
  const at = own.indexOf(task);
  const [before, after] = [own[at - 1], own[at + 1]];
  return {
    up: before === undefined ? null : { before: before.task_id },
    down: after === undefined ? null : { before: afterOf(board, after) },
  };
}

/** Where a task usually goes next. `null` for one that is closed. */
export function nextOf(
  { state, plan }: Task,
  mayApprove: boolean,
): {
  readonly to: Schemas['TaskState'];
  readonly say: 'planIt' | 'start' | 'askForLook' | 'finish';
} | null {
  const asks = plan.review === 'needed' && !mayApprove;
  switch (state) {
    case 'backlog':
      return { to: 'todo', say: 'planIt' };
    case 'todo':
      return { to: 'in_progress', say: 'start' };
    case 'in_progress':
      return plan.review === 'needed'
        ? { to: 'in_review', say: 'askForLook' }
        : { to: 'done', say: 'finish' };
    case 'in_review':
      return asks ? null : { to: 'done', say: 'finish' };
    case 'done':
    case 'cancelled':
      return null;
  }
}
