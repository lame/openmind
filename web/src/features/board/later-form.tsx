import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { ChoicesField, LongTextField } from '../../parts/form.tsx';
import { Note, Row } from '../../ui/page.tsx';
import { afterOf, moveOf } from './facts.ts';
import { nextWeekDay } from './picked.ts';
import type { BoardInfo, Task } from './place.ts';

/** Where a task was before it was put off, for who changes their mind. */
export interface Before {
  readonly task: Task;
  readonly after: string | null;
}

const WAYS = ['next_week', 'backlog'] as const satisfies readonly Schemas['PostponeTo'][];

/** For a task that does not fit this week. */
export function Later({
  board,
  task,
  onDone,
  cancel,
}: {
  board: BoardInfo;
  task: Task;
  onDone: (before: Before) => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const { plan } = task;
  const day = nextWeekDay(plan.due_on, board.today);
  const project = board.projects.find(({ project_id }) => project_id === plan.project_id)?.plan;
  const ends = project?.due_on;
  const before = { task, after: afterOf(board, task) };
  return (
    <ActForm
      path="/api/v1/tasks/postpone"
      version={task.version}
      submit={texts.putOff}
      read={(typed, version) => ({
        task_id: task.task_id,
        to: WAYS.find((one) => one === typed.text('to')) ?? 'next_week',
        reason: typed.text('reason'),
        version,
      })}
      onDone={() => {
        onDone(before);
      }}
      more={cancel}
    >
      <ChoicesField
        name="to"
        kind="one"
        label={texts.whereTo}
        chosen={['next_week']}
        choices={[
          ['next_week', texts.toNextWeek(dateText(day, language))],
          ['backlog', texts.toBacklog],
        ]}
      />
      {ends != null && ends < day && <Note>{texts.projectEnds(dateText(ends, language))}</Note>}
      <LongTextField name="reason" label={texts.whyLater} hint={texts.whyLaterHint} />
    </ActForm>
  );
}

/** Says that it was put off, and brings it back as it was. */
export function PutBack({
  board,
  task,
  before: { task: was, after },
  onDone,
}: {
  board: BoardInfo;
  task: Task;
  before: Before;
  onDone: () => void;
}) {
  const texts = useMessages().boardPage;
  const { starts_on, due_on, task_lane_id } = was.plan;
  const isThere = board.tasks.some((one) => one.task_id === after && one.state === was.state);
  return (
    <Row>
      <Note>{texts.wasPutOff}</Note>
      <ActButton
        path="/api/v1/tasks/move"
        input={moveOf(task, {
          state: was.state,
          task_lane_id,
          before: isThere ? after : null,
          days: { starts_on, due_on },
        })}
        onDone={onDone}
      >
        {texts.putBack}
      </ActButton>
    </Row>
  );
}
