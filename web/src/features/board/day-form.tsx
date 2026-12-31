import type { ReactNode } from 'react';
import { dayText, later, weekOf } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Row } from '../../ui/page.tsx';
import { afterOf, moveOf } from './facts.ts';
import type { BoardInfo, Task } from './place.ts';

/** When a task is due: one of the days that people choose most, or any other. One from the backlog is
 * planned with that, with or without a day. */
export function DayForm({
  board,
  task,
  onDone,
  cancel,
}: {
  board: BoardInfo;
  task: Task;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const { plan, version } = task;
  const waits = task.state === 'backlog';
  const moveTo = (due_on: string | null, opened: number) => {
    const { starts_on } = plan;
    const isKept = starts_on !== null && due_on !== null && starts_on <= due_on;
    return moveOf(task, {
      version: opened,
      ...(waits ? { state: 'todo' } : { before: afterOf(board, task) }),
      days: { starts_on: isKept ? starts_on : null, due_on },
    });
  };
  const [monday = board.today] = weekOf(later(board.today, 7));
  const tomorrow = later(board.today, 1);
  const quick = [
    [board.today, texts.today],
    [tomorrow, texts.tomorrow],
    [monday, texts.nextMonday],
  ] as const;
  return (
    <>
      <Row>
        {quick
          // On a Sunday, tomorrow is the next Monday.
          .filter(([day], at) => quick.findIndex(([one]) => one === day) === at)
          .map(([day, name]) => (
            <ActButton
              key={day}
              path="/api/v1/tasks/move"
              input={moveTo(day, version)}
              said={`${name}, ${dayText(day, language)}`}
              onDone={onDone}
            >
              {name}
            </ActButton>
          ))}
      </Row>
      <ActForm
        path="/api/v1/tasks/move"
        version={version}
        submit={waits ? texts.planIt : texts.setDay}
        marks={{ days: ['due_on'] }}
        read={(typed, opened) => moveTo(typed.maybe('due_on'), opened)}
        onDone={onDone}
        more={cancel}
      >
        <TextField
          name="due_on"
          type="date"
          label={texts.anotherDay}
          hint={texts.anotherDayHint}
          value={plan.due_on ?? ''}
        />
      </ActForm>
    </>
  );
}
