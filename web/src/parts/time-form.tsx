import type { ReactNode } from 'react';
import type { Schemas } from '../api/client.ts';
import { hoursTyped, minutesOf } from '../domain/hours.ts';
import type { Typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import type { Choice } from '../ui/field.tsx';
import { ActForm } from './act.tsx';
import { LongTextField, SelectField, TextField } from './form.tsx';
import { useMe } from './me.ts';

/** What a line already says, or what is proposed for a new one. */
export interface TimeLine {
  /** Of the line that it replaces. */
  readonly id?: string;
  readonly day?: string;
  readonly minutes?: number | null;
  readonly note?: string;
}

const misfits = (typed: Typed): string[] =>
  minutesOf(typed.text('minutes')) === null ? ['minutes'] : [];

/** Writes time down: for one task, or for one of those to choose from. */
export function TimeForm({
  studioId,
  personId,
  today,
  line = {},
  taskId,
  tasks,
  onDone,
  more,
}: {
  studioId: string;
  /** Whose card it is. Without it, the reader's own. */
  personId?: string;
  today: string;
  line?: TimeLine;
  taskId: string | null;
  /** With their titles. Without them it is for that task alone. */
  tasks?: readonly Choice[];
  onDone: () => void;
  more: ReactNode;
}) {
  const texts = useMessages().timePage;
  const me = useMe();
  const taskOf = (typed: Typed): string | null =>
    tasks === undefined ? taskId : typed.maybe('task_id');
  const planOf = (typed: Typed): Schemas['TimeLinePlan'] => ({
    day: typed.text('day'),
    task_id: taskOf(typed),
    minutes: minutesOf(typed.text('minutes')) ?? 0,
    note: typed.text('note'),
  });
  return (
    <ActForm
      path="/api/v1/time-cards/lines/save"
      needs={(typed) => ['day', 'minutes', ...(taskOf(typed) === null ? ['note'] : [])]}
      misfits={misfits}
      read={(typed) => ({
        studio_id: studioId,
        person_id: personId ?? me?.person_id ?? '',
        time_line_id: line.id ?? null,
        plan: planOf(typed),
      })}
      onDone={onDone}
      more={more}
    >
      <TextField name="day" type="date" label={texts.day} value={line.day ?? today} />
      {tasks !== undefined && (
        <SelectField
          name="task_id"
          label={texts.what}
          value={taskId ?? ''}
          choices={[['', texts.other], ...tasks]}
        />
      )}
      <TextField
        name="minutes"
        label={texts.hoursField}
        hint={texts.hoursHint}
        value={hoursTyped(line.minutes)}
      />
      <LongTextField name="note" label={texts.note} hint={texts.noteHint} value={line.note} />
    </ActForm>
  );
}
