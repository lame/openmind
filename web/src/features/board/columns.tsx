import { useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Board, type Place } from '../../ui/board.tsx';
import { Note } from '../../ui/page.tsx';
import { COLUMNS, isOpen, lanesOf, moved, NO_ROW, useTaskFacts } from './facts.ts';
import { Filters, type InStudio, picked } from './filters.tsx';
import { type BoardInfo, type Task } from './place.ts';

/** The rows of the board. The one for tasks without a row comes last, where there are any. */
function rowsOf(board: BoardInfo, tasks: readonly Task[], noRow: string) {
  const lanes = lanesOf(board);
  const isLoose = tasks.some(({ plan }) => !lanes.some(([id]) => id === plan.task_lane_id));
  return isLoose || lanes.length === 0 ? [...lanes, [NO_ROW, noRow] as const] : lanes;
}

/** The columns of the board. A card can be dragged, or opened and moved there. */
export function Columns(facts: InStudio) {
  const { board, place, openTask } = facts;
  const texts = useMessages().boardPage;
  const factsOf = useTaskFacts(board);
  const { move, tasks, failure, isBusy } = useMoves(board);
  const shown = picked(tasks, place).filter(
    ({ state }) => state !== 'backlog' && state !== 'cancelled',
  );
  const rows = rowsOf(board, shown, texts.noRow);
  return (
    <>
      <Filters {...facts} state="todo" />
      <Failed failure={failure} />
      <Board
        columns={COLUMNS.map((column) => [column, texts.states[column]])}
        rows={rows}
        cards={shown.map((task) => {
          const lane = task.plan.task_lane_id;
          return {
            id: task.task_id,
            column: task.state,
            row: rows.some(([id]) => id === lane) ? (lane ?? NO_ROW) : NO_ROW,
            title: task.plan.title,
            isClosed: !isOpen(task),
            ...factsOf(task),
          };
        })}
        onOpen={openTask}
        onDrop={move}
        isBusy={isBusy}
      />
      <Note>
        {texts.howToMove} {texts.recent}
      </Note>
    </>
  );
}

/** Shows a card in its new place at once, and back in the old one if the server says no. */
function useMoves(board: BoardInfo) {
  const acting = useAct('/api/v1/tasks/move');
  const [going, setGoing] = useState<{ id: string; place: Place } | null>(null);
  const move = async (id: string, place: Place) => {
    const [task, state] = [
      board.tasks.find(({ task_id }) => task_id === id),
      COLUMNS.find((column) => column === place.column),
    ];
    // One after the other: each move needs the version that the one before made.
    if (task === undefined || state === undefined || going !== null) {
      return;
    }
    setGoing({ id, place });
    await acting.act({
      task_id: id,
      state,
      task_lane_id: place.row === NO_ROW ? null : place.row,
      before: place.before,
      version: task.version,
    });
    setGoing(null);
  };
  const column = COLUMNS.find((one) => one === going?.place.column);
  return {
    failure: acting.failure,
    isBusy: going !== null,
    move: (id: string, place: Place) => void move(id, place),
    tasks:
      going === null || column === undefined
        ? board.tasks
        : moved(board.tasks, going.id, { ...going.place, column }),
  };
}
