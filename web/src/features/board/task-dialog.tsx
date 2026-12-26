import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, later, momentText, onClock } from '../../domain/days.ts';
import { hoursText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { LongTextField, SelectField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { TimeForm } from '../../parts/time-form.tsx';
import { Button, Dialog, Item, List, Note, Prose, Row } from '../../ui/page.tsx';
import { choicesOf, lanesOf, nextOf, useTaskFacts } from './facts.ts';
import type { BoardInfo, Task } from './place.ts';
import { ChangeTask } from './task-fields.tsx';

interface Around {
  readonly studioId: string;
  readonly board: BoardInfo;
  readonly zone: string;
  readonly mayApprove: boolean;
}

/** One task over the page: what it says, what happened to it, and what can be done with it. */
export function TaskDialog({
  taskId,
  onClose,
  ...around
}: Around & { taskId: string; onClose: () => void }) {
  const texts = useMessages().boardPage;
  const reading = useRead('/api/v1/tasks/one', { task_id: taskId });
  const title =
    reading.outcome?.type === 'ok' ? reading.outcome.value.task.plan.title : texts.title;
  return (
    <Dialog title={title} onClose={onClose}>
      <Shown reading={reading}>
        {({ task, log }) => <Inside {...around} task={task} log={log} onClose={onClose} />}
      </Shown>
    </Dialog>
  );
}

/** Time can be written for what is open or was finished in the last two weeks. */
const takesTime = ({ state, closed_at: closed }: Task, { board, zone }: Around): boolean =>
  state !== 'cancelled' && (closed == null || onClock(zone, closed).day >= later(board.today, -14));

function Inside({
  task,
  log,
  onClose,
  ...around
}: Around & {
  task: Task;
  log: readonly Schemas['TaskLogLine'][];
  onClose: () => void;
}) {
  const messages = useMessages();
  const [doing, setDoing] = useState<'look' | 'change' | 'move' | 'time'>('look');
  const back = () => {
    setDoing('look');
  };
  const cancel = (
    <Button quiet onPress={back}>
      {messages.cancel}
    </Button>
  );
  const forms = { ...around, task, onDone: back, cancel };
  return (
    <>
      {doing === 'change' && <ChangeTask {...forms} />}
      {doing === 'move' && <MoveTask {...forms} />}
      {doing === 'time' && (
        <TimeForm
          studioId={around.studioId}
          today={around.board.today}
          taskId={task.task_id}
          onDone={back}
          more={cancel}
        />
      )}
      {/* Only hidden, so that a comment that someone began to write is still there after it. */}
      <div hidden={doing !== 'look'}>
        <Facts board={around.board} task={task} />
        <Row>
          <Next task={task} mayApprove={around.mayApprove} />
          {(['move', 'change'] as const).map((one) => (
            <Button
              key={one}
              quiet
              onPress={() => {
                setDoing(one);
              }}
            >
              {messages.boardPage[one]}
            </Button>
          ))}
          {takesTime(task, around) && (
            <Button
              quiet
              onPress={() => {
                setDoing('time');
              }}
            >
              {messages.boardPage.logTime}
            </Button>
          )}
          <Button quiet onPress={onClose}>
            {messages.close}
          </Button>
        </Row>
        <Log lines={log} zone={around.zone} />
        <Comment taskId={task.task_id} />
      </div>
    </>
  );
}

function Facts({ board, task }: { board: BoardInfo; task: Task }) {
  const texts = useMessages().boardPage;
  const { lines, urgent } = useTaskFacts(board)(task);
  const lane = board.lanes.find(({ task_lane_id }) => task_lane_id === task.plan.task_lane_id);
  const facts = [texts.states[task.state], lane?.name, urgent, ...lines];
  return (
    <>
      <Note>{facts.filter((one) => one !== undefined).join(' · ')}</Note>
      {task.plan.notes !== '' && <Prose>{task.plan.notes}</Prose>}
    </>
  );
}

function Next({ task, mayApprove }: { task: Task; mayApprove: boolean }) {
  const texts = useMessages().boardPage;
  const next = nextOf(task, mayApprove);
  return next === null ? null : (
    <ActButton
      path="/api/v1/tasks/move"
      input={{
        task_id: task.task_id,
        version: task.version,
        state: next.to,
        task_lane_id: task.plan.task_lane_id,
        before: null,
      }}
    >
      {texts[next.say]}
    </ActButton>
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

/** What else is in a column, and what the task comes before there now. Whoever changes only the row
 * leaves the card where it stands. */
function columnOf({ tasks }: BoardInfo, { task_id, state }: Task, to: Schemas['TaskState']) {
  const column = tasks.filter((one) => one.state === to);
  const at = column.findIndex((one) => one.task_id === task_id);
  return {
    others: column.filter((one) => one.task_id !== task_id),
    after: to === state ? (column[at + 1]?.task_id ?? '') : '',
  };
}

/** The same as dragging it, for a keyboard and a phone. */
function MoveTask({
  board,
  task,
  mayApprove,
  onDone,
  cancel,
}: Around & { task: Task; onDone: () => void; cancel: ReactNode }) {
  const texts = useMessages().boardPage;
  const { task_id, version, plan } = task;
  const [to, setTo] = useState<Schemas['TaskState']>(task.state);
  const isKept = plan.review === 'needed' && !mayApprove && task.state !== 'done';
  const { others, after } = columnOf(board, task, to);
  return (
    <ActForm
      path="/api/v1/tasks/move"
      version={version}
      submit={texts.move}
      read={(typed, opened) => ({
        task_id,
        version: opened,
        state: to,
        task_lane_id: board.lanes.length === 0 ? plan.task_lane_id : typed.maybe('task_lane_id'),
        before: typed.maybe('before'),
      })}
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
      {to !== 'done' && to !== 'cancelled' && others.length > 0 && (
        <SelectField
          key={to}
          name="before"
          label={texts.place}
          value={after}
          choices={[
            ['', texts.last],
            ...others.map((one) => [one.task_id, one.plan.title] as const),
          ]}
        />
      )}
    </ActForm>
  );
}

type Value = (value: string, texts: Messages['boardPage'], language: string) => string;

const inWords: Value = (value, texts) => {
  const { states, priorities, needed, not_needed } = texts;
  const words: Readonly<Record<string, string>> = { ...states, ...priorities, needed, not_needed };
  return words[value] ?? value;
};
const asDay: Value = (value, _, language) => dateText(value, language);
/** Names come from the server as they are. */
const asIs: Value = (value) => value;

/** What a part of a task was or became. */
const VALUES: Readonly<Partial<Record<Schemas['TaskLogKind'], Value>>> = {
  made: inWords,
  state: inWords,
  priority: inWords,
  review: inWords,
  starts_on: asDay,
  due_on: asDay,
  minutes: (value, texts, language) => texts.hours(hoursText(Number(value), language)),
};

function Log({ lines, zone }: { lines: readonly Schemas['TaskLogLine'][]; zone: string }) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const say = (line: Schemas['TaskLogLine']): string => {
    const [was, isNow] = [line.was, line.is_now].map((one) =>
      one == null ? '' : (VALUES[line.what] ?? asIs)(one, texts, language),
    );
    const change = [was, isNow].filter((one) => one !== '' && one !== undefined).join(' → ');
    return [texts.parts[line.what], change].filter((one) => one !== '').join(': ');
  };
  return (
    <>
      <h3>{texts.history}</h3>
      <List>
        {lines.map((line, at) => (
          // Lines are only ever added after the others.
          <Item key={`${line.at} ${String(at)}`}>
            <Note>
              {line.by_program ? texts.withProgram(line.person) : line.person} ·{' '}
              {momentText(line.at, language, zone)}
            </Note>
            {line.what === 'comment' ? <Prose>{line.is_now ?? ''}</Prose> : <p>{say(line)}</p>}
          </Item>
        ))}
      </List>
    </>
  );
}

function Comment({ taskId }: { taskId: string }) {
  const texts = useMessages().boardPage;
  const [sent, setSent] = useState(0);
  return (
    <ActForm
      // Empty again once it was sent, and not before.
      key={sent}
      onDone={() => {
        setSent(sent + 1);
      }}
      path="/api/v1/tasks/comment"
      submit={texts.send}
      needs={() => ['text']}
      read={(typed) => ({ task_id: taskId, text: typed.text('text') })}
    >
      <LongTextField name="text" label={texts.comment} />
    </ActForm>
  );
}
