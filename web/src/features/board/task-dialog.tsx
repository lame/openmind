import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, later, momentText, onClock } from '../../domain/days.ts';
import { lengthText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { LongTextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { TimeForm } from '../../parts/time-form.tsx';
import { Button, Dialog, Item, List, Note, Prose, Row } from '../../ui/page.tsx';
import { DayForm } from './day-form.tsx';
import { moveOf, nextOf, useTaskFacts } from './facts.ts';
import { type Before, Later, PutBack } from './later-form.tsx';
import { type Going, MoveTask, SendBack } from './move-form.tsx';
import { isForNow } from './picked.ts';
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
  const [doing, setDoing] = useState<Doing | null>(null);
  const [before, setBefore] = useState<Before | null>(null);
  const back = () => {
    setDoing(null);
  };
  const cancel = (
    <Button quiet onPress={back}>
      {messages.cancel}
    </Button>
  );
  return (
    <>
      <Steps
        {...around}
        doing={doing}
        task={task}
        onDone={back}
        cancel={cancel}
        onLater={(was) => {
          setBefore(was);
          back();
        }}
      />
      {/* Only hidden, so that a comment that someone began to write is still there after it. */}
      <div hidden={doing !== null}>
        <Facts {...around} task={task} />
        {/* Only until something else happens to it. */}
        {before !== null && task.version === before.task.version + 1 && (
          <PutBack
            board={around.board}
            task={task}
            before={before}
            onDone={() => {
              setBefore(null);
            }}
          />
        )}
        <Row>
          <Next task={task} mayApprove={around.mayApprove} />
          {stepsOf(task, around).map((one) => (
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

/** What can be done with a task that needs a form. */
type Doing = 'sendBack' | 'setDay' | 'planIt' | 'cantFit' | 'move' | 'change' | 'logTime';

function stepsOf(task: Task, around: Around): readonly Doing[] {
  const { state } = task;
  const isUnderWay = state === 'todo' || state === 'in_progress';
  const all: readonly (readonly [Doing, boolean])[] = [
    ['planIt', state === 'backlog'],
    ['sendBack', state === 'in_review'],
    ['setDay', isUnderWay],
    ['cantFit', isUnderWay && isForNow(task, around.board.today)],
    ['move', true],
    ['change', true],
    ['logTime', takesTime(task, around)],
  ];
  return all.filter(([, isThere]) => isThere).map(([one]) => one);
}

/** Back to who did it. */
const toWork = ({ plan: { task_lane_id } }: Task): Going => ({
  state: 'in_progress',
  task_lane_id,
  before: null,
});

function Steps({
  doing,
  onLater,
  ...forms
}: Around & {
  doing: Doing | null;
  task: Task;
  onDone: () => void;
  cancel: ReactNode;
  onLater: (before: Before) => void;
}) {
  switch (doing) {
    case null:
      return null;
    case 'sendBack':
      return <SendBack {...forms} to={toWork(forms.task)} />;
    case 'setDay':
    case 'planIt':
      return <DayForm {...forms} />;
    case 'cantFit':
      return <Later {...forms} onDone={onLater} />;
    case 'move':
      return <MoveTask {...forms} />;
    case 'change':
      return <ChangeTask {...forms} />;
    case 'logTime':
      return (
        <TimeForm
          studioId={forms.studioId}
          today={forms.board.today}
          taskId={forms.task.task_id}
          onDone={forms.onDone}
          more={forms.cancel}
        />
      );
  }
}

function Facts({ board, zone, task }: Around & { task: Task }) {
  const texts = useMessages().boardPage;
  const { lines, urgent } = useTaskFacts(board, zone)(task);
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
  // From the backlog, it asks for a day.
  return next === null || next.say === 'planIt' ? null : (
    <ActButton path="/api/v1/tasks/move" input={moveOf(task, { state: next.to })}>
      {texts[next.say]}
    </ActButton>
  );
}

type Value = (value: string, texts: Messages['boardPage'], language: string) => string;

const inWords: Value = (value, texts) => {
  const { states, priorities, needed, not_needed } = texts;
  const words: Readonly<Record<string, string>> = {
    ...states,
    ...priorities,
    needed,
    not_needed,
  };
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
  minutes: (value) => lengthText(Number(value)),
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
