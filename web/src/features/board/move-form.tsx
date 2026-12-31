import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { LongTextField, SelectField } from '../../parts/form.tsx';
import { Note } from '../../ui/page.tsx';
import { afterOf, choicesOf, lanesOf, moveOf, needsReason } from './facts.ts';
import type { BoardInfo, Task } from './place.ts';

interface Asked {
  readonly task: Task;
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

/** Where a task goes. */
export interface Going {
  readonly state: Schemas['TaskState'];
  readonly task_lane_id: string | null;
  readonly before: string | null;
}

/** A task that waited for a look goes back, once someone said why. */
export function SendBack({ task, to, onDone, cancel }: Asked & { to: Going }) {
  const texts = useMessages().boardPage;
  return (
    <ActForm
      path="/api/v1/tasks/move"
      version={task.version}
      submit={texts.sendBack}
      needs={() => ['comment']}
      read={(typed, version) => moveOf(task, { ...to, comment: typed.text('comment'), version })}
      onDone={onDone}
      more={cancel}
    >
      <LongTextField name="comment" label={texts.whyBack} />
    </ActForm>
  );
}

const STATES = [
  'backlog',
  'todo',
  'in_progress',
  'in_review',
  'done',
  'cancelled',
] as const satisfies readonly Schemas['TaskState'][];

/** The same as dragging it, for a keyboard and a phone. */
export function MoveTask({
  board,
  task,
  mayApprove,
  onDone,
  cancel,
}: Asked & { board: BoardInfo; mayApprove: boolean }) {
  const texts = useMessages().boardPage;
  const { version, plan } = task;
  const [to, setTo] = useState<Schemas['TaskState']>(task.state);
  const isKept = plan.review === 'needed' && !mayApprove && task.state !== 'done';
  const asks = needsReason(task.state, to);
  return (
    <ActForm
      path="/api/v1/tasks/move"
      version={version}
      submit={texts.move}
      needs={() => (asks ? ['comment'] : [])}
      read={(typed, opened) =>
        moveOf(task, {
          version: opened,
          state: to,
          task_lane_id: board.lanes.length === 0 ? plan.task_lane_id : typed.maybe('task_lane_id'),
          before: typed.maybe('before'),
          comment: typed.text('comment'),
        })
      }
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="state"
        label={texts.parts.state}
        value={task.state}
        choices={STATES.filter((one) => one !== 'done' || !isKept).map((one) => [
          one,
          texts.states[one],
        ])}
        onPick={(picked) => {
          setTo(STATES.find((one) => one === picked) ?? to);
        }}
      />
      {board.lanes.length > 0 && (
        <SelectField
          name="task_lane_id"
          label={texts.parts.lane}
          value={plan.task_lane_id ?? ''}
          choices={choicesOf(lanesOf(board), plan.task_lane_id, {
            none: texts.noRow,
            gone: texts.gone,
          })}
        />
      )}
      <InColumn board={board} task={task} to={to} />
      {asks && <LongTextField name="comment" label={texts.whyBack} />}
    </ActForm>
  );
}

/** Its place among the others there, and what it loses on the way. */
function InColumn({ board, task, to }: { board: BoardInfo; task: Task; to: Schemas['TaskState'] }) {
  const texts = useMessages().boardPage;
  const { starts_on, due_on } = task.plan;
  const others = board.tasks.filter((one) => one.state === to && one.task_id !== task.task_id);
  const losesDays = to === 'backlog' && (starts_on !== null || due_on !== null);
  return (
    <>
      {to !== 'done' && to !== 'cancelled' && others.length > 0 && (
        <SelectField
          key={to}
          name="before"
          label={texts.place}
          value={to === task.state ? (afterOf(board, task) ?? '') : ''}
          choices={[
            ['', texts.last],
            ...others.map((one) => [one.task_id, one.plan.title] as const),
          ]}
        />
      )}
      {losesDays && <Note>{texts.losesDays}</Note>}
    </>
  );
}
