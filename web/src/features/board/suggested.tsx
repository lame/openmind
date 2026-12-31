import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import type { Failure } from '../../api/client.ts';
import { dayText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ChoicesField, Form } from '../../parts/form.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { afterOf, moveOf } from './facts.ts';
import type { BoardInfo, Task } from './place.ts';

type Suggestion = Schemas['SuggestedDay'];

/** A task that has to be done on a day cannot begin after it. */
const toDay = (board: BoardInfo, task: Task, due_on: string): Schemas['MoveTask'] => {
  const { starts_on } = task.plan;
  return moveOf(task, {
    before: afterOf(board, task),
    days: { starts_on: starts_on !== null && starts_on <= due_on ? starts_on : null, due_on },
  });
};

/** Other days for tasks that do not fit where they are. Nothing moves until someone says so. */
export function Suggested({
  board,
  suggestions,
}: {
  board: BoardInfo;
  suggestions: readonly Suggestion[];
}) {
  const texts = useMessages().boardPage;
  const language = useLanguage();
  const moving = useAct('/api/v1/tasks/move');
  const waiting = useAct('/api/v1/tasks/postpone');
  const [isBusy, setIsBusy] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const follow = ({ task_id, to }: Suggestion) => {
    const task = board.tasks.find((one) => one.task_id === task_id);
    if (task === undefined) {
      return null;
    }
    return to == null
      ? waiting.act({ task_id, to: 'backlog', reason: '', version: task.version })
      : moving.act(toDay(board, task, to));
  };
  const send = async (chosen: readonly string[]) => {
    setIsBusy(true);
    setFailure(undefined);
    for (const one of suggestions.filter(({ task_id }) => chosen.includes(task_id))) {
      // One after the other, so that a failure says how far it came. Each has its own version.
      const outcome = await follow(one);
      if (outcome !== null && outcome.type !== 'ok') {
        setFailure(outcome);
        break;
      }
    }
    setIsBusy(false);
  };
  return (
    <Section title={texts.suggested}>
      <Note>{texts.suggestedWhy}</Note>
      <Form
        acting={{ busy: isBusy, failure }}
        submit={texts.followThem}
        onSend={(typed) => {
          void send(typed.all('move'));
        }}
      >
        <ChoicesField
          name="move"
          kind="any"
          label={texts.moveThese}
          chosen={suggestions.map(({ task_id }) => task_id)}
          choices={suggestions.map(({ task_id, title, due_on, to }) => [
            task_id,
            to == null
              ? texts.moveToBacklog(title, dayText(due_on, language))
              : texts.moveToDay(title, dayText(due_on, language), dayText(to, language)),
          ])}
        />
      </Form>
    </Section>
  );
}
