import type { Schemas } from '../../api/client.ts';
import type { Task } from './place.ts';

/** What the backlog of one person is sorted into. What did not fit its week comes first. */
export const GROUPS = ['carried', 'high', 'medium', 'low'] as const;
export type Group = (typeof GROUPS)[number];

export const groupOf = ({ carried_from, plan }: Task): Group =>
  carried_from == null ? plan.priority : 'carried';

/** The tasks as they are shown: by group, and within one as the backlog has them. */
export const sorted = (tasks: readonly Task[]): readonly Task[] =>
  GROUPS.flatMap((group) => tasks.filter((task) => groupOf(task) === group));

export interface Step {
  /** Missing where it stays as it is. */
  readonly priority?: Schemas['Priority'];
  /** The task that comes right after. `null` for the end of the backlog. */
  readonly before: string | null;
}

const asPriority = (group: Group): Step['priority'] => (group === 'carried' ? undefined : group);

/** The step into another group. Nobody can put a task back among those that were carried over. */
const into = (group: Group | undefined, before: string | null): Step | null => {
  const priority = group === undefined ? undefined : asPriority(group);
  return priority === undefined ? null : { priority, before };
};

/** One place earlier among the tasks of a person, or to the end of the group before. */
export function up(tasks: readonly Task[], task: Task): Step | null {
  const group = groupOf(task);
  const own = tasks.filter((one) => groupOf(one) === group);
  const before = own[own.indexOf(task) - 1];
  return before === undefined
    ? into(GROUPS[GROUPS.indexOf(group) - 1], null)
    : { before: before.task_id };
}

/** One place later, or to the beginning of the next group. */
export function down(tasks: readonly Task[], task: Task): Step | null {
  const group = groupOf(task);
  const own = tasks.filter((one) => groupOf(one) === group);
  const at = own.indexOf(task);
  if (at < own.length - 1) {
    return { before: own[at + 2]?.task_id ?? null };
  }
  const next = GROUPS[GROUPS.indexOf(group) + 1];
  const first = tasks.find((one) => groupOf(one) === next);
  return into(next, first?.task_id ?? null);
}

/** Dropped onto another task: right before that one, and as urgent. */
export function onto(task: Task, other: Task): Step | null {
  const [from, to] = [groupOf(task), groupOf(other)];
  if (task === other || (to === 'carried' && from !== 'carried')) {
    return null;
  }
  const priority = from === to ? undefined : asPriority(to);
  return { before: other.task_id, ...(priority !== undefined && { priority }) };
}

/** Dropped onto the name of a group: to its beginning. */
export function atTop(tasks: readonly Task[], task: Task, group: Group): Step | null {
  const first = tasks.find((one) => groupOf(one) === group);
  return first === undefined ? into(group, null) : onto(task, first);
}
