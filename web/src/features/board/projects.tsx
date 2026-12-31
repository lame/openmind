import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { dateText } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Button, Item, List, Note } from '../../ui/page.tsx';
import { choicesOf, peopleOf } from './facts.ts';
import type { InStudio } from './filters.tsx';
import { EVERYONE } from './picked.ts';
import type { BoardInfo, Project } from './place.ts';

type Plan = Schemas['ProjectPlan'];

const STATES = ['open', 'done', 'dropped'] as const satisfies readonly Schemas['ProjectState'][];
const FRESH: Plan = {
  name: '',
  led_by: null,
  starts_on: null,
  due_on: null,
  state: 'open',
};

const readPlan = (typed: Typed): Plan => ({
  name: typed.text('name'),
  led_by: typed.maybe('led_by'),
  starts_on: typed.maybe('starts_on'),
  due_on: typed.maybe('due_on'),
  state: STATES.find((one) => one === typed.text('state')) ?? 'open',
});
const needs = () => ['name'];

/** What takes several tasks, and how far it is. */
export function Projects({ studioId, board, go }: InStudio) {
  const texts = useMessages().boardPage;
  return (
    <>
      {board.projects.length === 0 ? (
        <Note>{texts.noProjects}</Note>
      ) : (
        <List>
          {board.projects.map((project) => (
            <OneProject
              key={project.project_id}
              board={board}
              project={project}
              onTasks={() => {
                go({
                  view: 'board',
                  project: project.project_id,
                  who: EVERYONE,
                  when: undefined,
                });
              }}
            />
          ))}
        </List>
      )}
      <OpenForm label={texts.addProject}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/projects/create"
            needs={needs}
            read={(typed) => ({ studio_id: studioId, plan: readPlan(typed) })}
            onDone={close}
            more={cancel}
          >
            <Fields board={board} plan={FRESH} />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}

function useProjectFacts(board: BoardInfo): (project: Project) => string {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  return ({ plan, leader, tasks, tasks_done }) => {
    const isLate = plan.state === 'open' && plan.due_on !== null && plan.due_on < board.today;
    const due = plan.due_on === null ? '' : dateText(plan.due_on, language);
    return [
      texts.projectStates[plan.state],
      texts.progress(tasks_done, tasks),
      leader ?? '',
      plan.starts_on === null ? '' : texts.from(dateText(plan.starts_on, language)),
      due === '' ? '' : isLate ? texts.late(due) : texts.due(due),
    ]
      .filter((one) => one !== '')
      .join(' · ');
  };
}

function OneProject({
  board,
  project,
  onTasks,
}: {
  board: BoardInfo;
  project: Project;
  onTasks: () => void;
}) {
  const texts = useMessages().boardPage;
  const factsOf = useProjectFacts(board);
  const { project_id, plan, version, tasks, tasks_done } = project;
  const change = (close: () => void, cancel: ReactNode) => (
    <ActForm
      path="/api/v1/projects/change"
      version={version}
      needs={needs}
      read={(typed, opened) => ({
        project_id,
        version: opened,
        plan: readPlan(typed),
      })}
      onDone={close}
      more={cancel}
    >
      <Fields board={board} plan={plan} leader={project.leader} />
    </ActForm>
  );
  return (
    <Item
      actions={
        <>
          <Button quiet said={`${texts.itsTasks}: ${plan.name}`} onPress={onTasks}>
            {texts.itsTasks}
          </Button>
          <OpenForm label={texts.change} said={`${texts.change}: ${plan.name}`}>
            {change}
          </OpenForm>
        </>
      }
    >
      <strong>{plan.name}</strong>
      {tasks > 0 && (
        <div>
          <progress value={tasks_done} max={tasks} aria-label={plan.name} />
        </div>
      )}
      <Note>{factsOf(project)}</Note>
    </Item>
  );
}

function Fields({
  board,
  plan,
  leader,
}: {
  board: BoardInfo;
  plan: Plan;
  leader?: string | null | undefined;
}) {
  const texts = useMessages().boardPage;
  return (
    <>
      <TextField name="name" label={texts.name} value={plan.name} />
      <SelectField
        name="led_by"
        label={texts.ledBy}
        value={plan.led_by ?? ''}
        choices={choicesOf(peopleOf(board), plan.led_by, {
          none: texts.nobody,
          gone: leader ?? texts.gone,
        })}
      />
      <TextField
        name="starts_on"
        type="date"
        label={texts.parts.starts_on}
        value={plan.starts_on ?? ''}
      />
      <TextField name="due_on" type="date" label={texts.parts.due_on} value={plan.due_on ?? ''} />
      <SelectField
        name="state"
        label={texts.projectState}
        value={plan.state}
        choices={STATES.map((one) => [one, texts.projectStates[one]])}
      />
    </>
  );
}
