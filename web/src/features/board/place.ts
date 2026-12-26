import type { Schemas } from '../../api/client.ts';

export type BoardInfo = Schemas['Board'];
export type Task = Schemas['TaskInfo'];
export type TaskPlan = Schemas['TaskPlan'];
export type State = Schemas['TaskState'];
export type Project = Schemas['ProjectInfo'];

export const VIEWS = ['board', 'backlog', 'projects', 'closed', 'lists'] as const;
export type View = (typeof VIEWS)[number];

/** What of the board is on the screen. */
export interface BoardPlace {
  readonly studio?: string | undefined;
  readonly view?: View | undefined;
  /** Only the tasks of one person, or of one project. */
  readonly person?: string | undefined;
  readonly project?: string | undefined;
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
    person: text('person'),
    project: text('project'),
    task: text('task'),
  });
}
