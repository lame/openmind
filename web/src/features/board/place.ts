import type { Schemas } from '../../api/client.ts';

export type BoardInfo = Schemas['Board'];
export type Task = Schemas['TaskInfo'];
export type TaskPlan = Schemas['TaskPlan'];
export type State = Schemas['TaskState'];
export type Project = Schemas['ProjectInfo'];

export const VIEWS = [
  'board',
  'week',
  'backlog',
  'projects',
  'timeline',
  'closed',
  'lists',
] as const;
export type View = (typeof VIEWS)[number];

/** Tasks that someone looks for because of a day, or because they wait for someone. */
export const WHENS = ['late', 'today', 'week', 'look'] as const;
export type When = (typeof WHENS)[number];

/** What of the board is on the screen. */
export interface BoardPlace {
  readonly studio?: string | undefined;
  readonly view?: View | undefined;
  /** Whose tasks: ids with commas between, `nobody` among them, or `all`. Without it, it follows from
   * the view. */
  readonly who?: string | undefined;
  /** Only one row, or `none` for what is in none. */
  readonly lane?: string | undefined;
  readonly project?: string | undefined;
  readonly when?: When | undefined;
  /** The one that is open over the page. */
  readonly task?: string | undefined;
}

/** Without what is not said, so that the address does not name it. */
export const tidy = (place: BoardPlace): BoardPlace =>
  Object.fromEntries(Object.entries(place).filter(([, value]) => value !== undefined));

export function readBoardPlace(search: Record<string, unknown>): BoardPlace {
  const text = (name: string): string | undefined => {
    const value = search[name];
    return typeof value === 'string' && value !== '' ? value : undefined;
  };
  return tidy({
    studio: text('studio'),
    view: VIEWS.find((one) => one === search['view']),
    who: text('who'),
    lane: text('lane'),
    project: text('project'),
    when: WHENS.find((one) => one === search['when']),
    task: text('task'),
  });
}
