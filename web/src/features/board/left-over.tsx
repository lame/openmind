import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { Form, SelectField } from '../../parts/form.tsx';
import { Note, Row } from '../../ui/page.tsx';
import { leftOf } from './picked.ts';
import type { BoardInfo, Task } from './place.ts';

const WAYS = [
  'this_week',
  'next_week',
  'backlog',
] as const satisfies readonly Schemas['PostponeTo'][];

/** What was left from before this week, and a way to decide about all of it at once. */
export function LeftOver({ board, tasks }: { board: BoardInfo; tasks: readonly Task[] }) {
  const texts = useMessages().boardPage;
  const left = leftOf(tasks, board.today);
  return left.length === 0 ? null : (
    <Row>
      <Note>{texts.leftOver(left.length)}</Note>
      <OpenForm label={texts.decide} title={texts.leftOver(left.length)}>
        {(close, cancel) => <Decide tasks={left} onDone={close} cancel={cancel} />}
      </OpenForm>
    </Row>
  );
}

function Decide({
  tasks,
  onDone,
  cancel,
}: {
  tasks: readonly Task[];
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const acting = useAct('/api/v1/tasks/postpone');
  // As they were when it opened. Those that have been decided about go from the page meanwhile.
  const [all] = useState(tasks);
  const [done, setDone] = useState<ReadonlySet<string>>(new Set());
  const [isBusy, setIsBusy] = useState(false);
  const send = async (ways: ReadonlyMap<string, Schemas['PostponeTo']>) => {
    setIsBusy(true);
    for (const { task_id, version } of all) {
      const to = ways.get(task_id);
      if (to !== undefined) {
        // One after the other, so that a failure says how far it came.
        const outcome = await acting.act({ task_id, to, reason: '', version });
        if (outcome.type !== 'ok') {
          setIsBusy(false);
          return;
        }
        setDone((before) => new Set([...before, task_id]));
      }
    }
    onDone();
  };
  const open = all.filter(({ task_id }) => !done.has(task_id));
  return (
    <Form
      acting={{ busy: isBusy, failure: acting.failure }}
      submit={texts.saveChoices}
      onSend={(typed) => {
        const ways = open.map(({ task_id }) => {
          const way = WAYS.find((one) => one === typed.text(task_id));
          return way === undefined ? [] : [[task_id, way] as const];
        });
        void send(new Map(ways.flat()));
      }}
      more={cancel}
    >
      {open.map(({ task_id, plan }) => (
        <SelectField
          key={task_id}
          name={task_id}
          label={plan.title}
          hint={plan.due_on === null ? undefined : texts.late(dateText(plan.due_on, language))}
          value=""
          choices={[['', texts.leaveIt], ...WAYS.map((one) => [one, texts.ways[one]] as const)]}
        />
      ))}
    </Form>
  );
}
