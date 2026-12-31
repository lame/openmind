import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { hoursTyped, lengthText, minutesOf } from '../../domain/hours.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { ChoicesField, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import type { Choice } from '../../ui/field.tsx';
import { choicesOf, lanesOf, peopleOf, projectsOf } from './facts.ts';
import type { BoardInfo, Task, TaskPlan } from './place.ts';

const PRIORITIES = ['high', 'medium', 'low'] as const satisfies readonly Schemas['Priority'][];

const readPlan = (typed: Typed): TaskPlan => ({
  title: typed.text('title'),
  notes: typed.text('notes'),
  task_lane_id: typed.maybe('task_lane_id'),
  task_kind_id: typed.maybe('task_kind_id'),
  project_id: typed.maybe('project_id'),
  person_id: typed.maybe('person_id'),
  priority: PRIORITIES.find((one) => one === typed.text('priority')) ?? 'medium',
  review: typed.isOn('review') && typed.text('review') === 'needed' ? 'needed' : 'not_needed',
  starts_on: typed.maybe('starts_on'),
  due_on: typed.maybe('due_on'),
  minutes: minutesOf(typed.text('minutes')),
});

const needs = () => ['title'];
/** Hours that are none. An empty field means what the kind usually takes. */
const misfits = (typed: Typed): string[] =>
  typed.text('minutes') !== '' && minutesOf(typed.text('minutes')) === null ? ['minutes'] : [];

interface Asked {
  readonly board: BoardInfo;
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

/** Where a new task can begin. What someone has just done is written down as finished. */
const BEGINNINGS = [
  'backlog',
  'todo',
  'in_progress',
  'done',
] as const satisfies readonly Schemas['TaskState'][];

export function NewTask({
  studioId,
  board,
  state,
  person,
  lane,
  project,
  onDone,
  cancel,
}: Asked & {
  studioId: string;
  state: Schemas['TaskState'];
  person: string | null;
  lane: string | null;
  project: string | null;
}) {
  const texts = useMessages().boardPage;
  const [into, setInto] = useState(state);
  const plan: TaskPlan = {
    title: '',
    notes: '',
    task_lane_id: lane,
    task_kind_id: null,
    project_id: project,
    person_id: person,
    priority: 'medium',
    review: 'not_needed',
    starts_on: null,
    due_on: null,
    minutes: null,
  };
  return (
    <ActForm
      path="/api/v1/tasks/create"
      needs={needs}
      misfits={misfits}
      read={(typed) => ({
        studio_id: studioId,
        state: into,
        plan: readPlan(typed),
      })}
      onDone={onDone}
      more={cancel}
    >
      <PlanFields board={board} plan={plan} mayLeaveOutLook hasDays={into !== 'backlog'}>
        <SelectField
          name="state"
          label={texts.beginsIn}
          value={state}
          choices={BEGINNINGS.map((one) => [
            one,
            one === 'done' ? texts.justDone : texts.states[one],
          ])}
          onPick={(picked) => {
            setInto(BEGINNINGS.find((one) => one === picked) ?? state);
          }}
        />
      </PlanFields>
    </ActForm>
  );
}

export function ChangeTask({
  board,
  task: { task_id, version, plan, person, state },
  mayApprove,
  onDone,
  cancel,
}: Asked & { task: Task; mayApprove: boolean }) {
  return (
    <ActForm
      path="/api/v1/tasks/change"
      version={version}
      needs={needs}
      misfits={misfits}
      read={(typed, opened) => ({
        task_id,
        version: opened,
        plan: readPlan(typed),
      })}
      onDone={onDone}
      more={cancel}
    >
      <PlanFields
        board={board}
        plan={plan}
        person={person}
        hasDays={state !== 'backlog'}
        mayLeaveOutLook={mayApprove || plan.review === 'not_needed'}
      />
    </ActForm>
  );
}

interface Fields {
  readonly board: BoardInfo;
  readonly plan: TaskPlan;
}

function PlanFields({
  board,
  plan,
  person = null,
  mayLeaveOutLook,
  hasDays,
  children,
}: Fields & {
  /** The name of who does it now. */
  person?: string | null | undefined;
  /** Only who may look over the work of others can say that nobody has to. */
  mayLeaveOutLook: boolean;
  /** In the backlog, a task has none. */
  hasDays: boolean;
  children?: ReactNode;
}) {
  const texts = useMessages().boardPage;
  const { parts } = texts;
  const looks = mayLeaveOutLook ? (['needed', 'not_needed'] as const) : (['needed'] as const);
  return (
    <>
      <TextField name="title" label={parts.title} value={plan.title} />
      <LongTextField name="notes" label={texts.notes} value={plan.notes} />
      <Pick
        name="person_id"
        part="person"
        none={texts.nobody}
        plan={plan}
        all={peopleOf(board)}
        gone={person}
      />
      {children}
      {hasDays && (
        <>
          <TextField name="due_on" type="date" label={parts.due_on} value={plan.due_on ?? ''} />
          <TextField
            name="starts_on"
            type="date"
            label={parts.starts_on}
            value={plan.starts_on ?? ''}
          />
        </>
      )}
      <Hours board={board} plan={plan} />
      <Pick name="task_lane_id" part="lane" none={texts.noRow} plan={plan} all={lanesOf(board)} />
      <Pick
        name="project_id"
        part="project"
        none={texts.noProject}
        plan={plan}
        all={projectsOf(board, plan.project_id)}
      />
      <SelectField
        name="priority"
        label={parts.priority}
        value={plan.priority}
        choices={PRIORITIES.map((one) => [one, texts.priorities[one]])}
      />
      <ChoicesField
        name="review"
        kind="one"
        label={parts.review}
        chosen={[plan.review]}
        choices={looks.map((one) => [one, texts[one]])}
      />
    </>
  );
}

/** One of a list, or none. Not asked where there is nothing to choose from. */
function Pick({
  name,
  part,
  none,
  plan,
  all,
  gone,
  onPick,
}: {
  name: 'person_id' | 'task_lane_id' | 'task_kind_id' | 'project_id';
  part: Schemas['TaskLogKind'];
  /** The words for none of them. */
  none: string;
  plan: TaskPlan;
  all: readonly Choice[];
  /** The name of one that is no longer in the list, where it is known. */
  gone?: string | null | undefined;
  onPick?: (id: string) => void;
}) {
  const texts = useMessages().boardPage;
  const chosen = plan[name];
  return all.length === 0 && chosen === null ? null : (
    <SelectField
      name={name}
      label={texts.parts[part]}
      value={chosen ?? ''}
      choices={choicesOf(all, chosen, { none, gone: gone ?? texts.gone })}
      {...(onPick !== undefined && { onPick })}
    />
  );
}

/** The kind of task, which says what one usually takes, and what this one takes. */
function Hours({ board, plan }: Fields) {
  const texts = useMessages().boardPage;
  const [kind, setKind] = useState(plan.task_kind_id);
  const usual = board.kinds.find(({ task_kind_id }) => task_kind_id === kind)?.minutes;
  return (
    <>
      <Pick
        name="task_kind_id"
        part="kind"
        none={texts.noKind}
        plan={plan}
        all={board.kinds.map(({ task_kind_id, name }) => [task_kind_id, name])}
        onPick={setKind}
      />
      <TextField
        name="minutes"
        label={texts.parts.minutes}
        hint={texts.hoursHint(usual === undefined ? null : lengthText(usual))}
        value={hoursTyped(plan.minutes)}
      />
    </>
  );
}
