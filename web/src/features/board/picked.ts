import { later, weekOf } from '../../domain/days.ts';
import { isOpen } from './facts.ts';
import type { BoardInfo, BoardPlace, Task, When } from './place.ts';

/** In the address, in place of ids. */
export const EVERYONE = 'all';
export const NOBODY = 'nobody';
export const NO_LANE = 'none';

/** Whether the reader has something to do on the board. */
export const hasOwn = ({ tasks }: BoardInfo, me: string): boolean =>
  tasks.some((task) => task.plan.person_id === me && task.state !== 'backlog' && isOpen(task));

/** Whose tasks are shown. `null` for everyone's. The board begins with the reader's own, where there
 * are any, and what waits for a look is of interest whoever did it. */
export function whoseOf(
  { who, when, view = 'board' }: BoardPlace,
  me: string,
  beginsWithOwn: boolean,
): readonly string[] | null {
  if (who !== undefined) {
    return who === EVERYONE ? null : who.split(',');
  }
  return beginsWithOwn && view === 'board' && when !== 'look' ? [me] : null;
}

/** With one more, or without one that was there. Nobody chosen means everyone. */
export function toggled(whose: readonly string[] | null, one: string): string {
  const others = (whose ?? []).filter((id) => id !== one);
  const now = whose?.includes(one) === true ? others : [...others, one];
  return now.length === 0 ? EVERYONE : now.join(',');
}

const isFor = (when: When, task: Task, today: string): boolean => {
  const { due_on } = task.plan;
  if (when === 'look') {
    return task.state === 'in_review';
  }
  if (!isOpen(task) || due_on === null) {
    return false;
  }
  switch (when) {
    case 'late':
      return due_on < today;
    case 'today':
      return due_on === today;
    case 'week':
      return weekOf(today).includes(due_on);
  }
};

/** Those that were asked for, leaving aside when they are due. */
export const pickedOf = (
  tasks: readonly Task[],
  { lane, project }: BoardPlace,
  whose: readonly string[] | null,
): readonly Task[] =>
  tasks.filter(
    ({ plan }) =>
      (whose === null || whose.includes(plan.person_id ?? NOBODY)) &&
      (lane === undefined || (plan.task_lane_id ?? NO_LANE) === lane) &&
      (project === undefined || plan.project_id === project),
  );

export const dueOf = (
  tasks: readonly Task[],
  when: When | undefined,
  today: string,
): readonly Task[] =>
  when === undefined ? tasks : tasks.filter((task) => isFor(when, task, today));

/** What someone still had to do before this week began. */
export const leftOf = (tasks: readonly Task[], today: string): readonly Task[] => {
  const [monday = today] = weekOf(today);
  return tasks.filter(
    ({ state, plan }) =>
      (state === 'todo' || state === 'in_progress') && plan.due_on !== null && plan.due_on < monday,
  );
};

/** Whether it is planned for this week or before, or without a day. */
export const isForNow = ({ plan }: Task, today: string): boolean => {
  const sunday = weekOf(today).at(-1) ?? today;
  return [plan.starts_on, plan.due_on].every((day) => day === null || day <= sunday);
};

/** The day that a task gets when it goes to the next week, as the server decides it. */
export function nextWeekDay(due: string | null, today: string): string {
  const [monday = today] = weekOf(today);
  const into = due === null ? 0 : weekOf(due).indexOf(due);
  return later(monday, 7 + into);
}

/** Whose week is shown: the one person that was asked for, or else the reader. */
export function personOf({ who }: BoardPlace, { people }: BoardInfo, me: string): string {
  const isThere = (id: string | undefined): id is string =>
    people.some(({ person_id }) => person_id === id);
  return isThere(who) ? who : isThere(me) ? me : (people[0]?.person_id ?? me);
}

/** What someone has to do now, in the order of the board: first what is under way. */
export const ownWeek = (tasks: readonly Task[], today: string): readonly Task[] =>
  (['in_progress', 'todo'] as const).flatMap((state) =>
    tasks.filter((task) => task.state === state && isForNow(task, today)),
  );
