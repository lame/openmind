import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { Select } from '../../ui/field.tsx';
import { Row } from '../../ui/page.tsx';
import { peopleOf, projectsOf } from './facts.ts';
import type { BoardInfo, BoardPlace, Task } from './place.ts';
import { NewTask } from './task-fields.tsx';

/** What each part of the page gets. */
export interface InStudio {
  readonly studioId: string;
  readonly board: BoardInfo;
  readonly place: BoardPlace;
  readonly go: (more: BoardPlace) => void;
  readonly openTask: (id: string) => void;
}

/** Those of the person and the project that were picked. */
export const picked = (tasks: readonly Task[], { person, project }: BoardPlace): readonly Task[] =>
  tasks.filter(
    ({ plan }) =>
      (person === undefined || plan.person_id === person) &&
      (project === undefined || plan.project_id === project),
  );

/** Which tasks to show, and a way to add one, which begins with what was picked. */
export function Filters({
  studioId,
  board,
  place,
  go,
  state,
}: InStudio & { state: Schemas['TaskState'] }) {
  const texts = useMessages().boardPage;
  const { person, project } = place;
  return (
    <Row>
      <Select
        name="person"
        label={texts.who}
        value={person ?? ''}
        choices={[['', texts.everyone], ...peopleOf(board)]}
        onPick={(id) => {
          go({ person: id === '' ? undefined : id });
        }}
      />
      {board.projects.length > 0 && (
        <Select
          key={project}
          name="project"
          label={texts.parts.project}
          value={project ?? ''}
          choices={[['', texts.allProjects], ...projectsOf(board, project)]}
          onPick={(id) => {
            go({ project: id === '' ? undefined : id });
          }}
        />
      )}
      <OpenForm label={texts.addTask}>
        {(close, cancel) => (
          <NewTask
            studioId={studioId}
            board={board}
            state={state}
            person={person ?? null}
            project={project ?? null}
            onDone={close}
            cancel={cancel}
          />
        )}
      </OpenForm>
    </Row>
  );
}
