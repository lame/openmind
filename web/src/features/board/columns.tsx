import { useEffect, useRef, useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Board, type BoardCard, type BoardRow, type Place } from '../../ui/board.tsx';
import { Button, Dialog, Note, Stack } from '../../ui/page.tsx';
import {
  COLUMNS,
  isLate,
  isOpen,
  lanesOf,
  moved,
  moveOf,
  needsReason,
  nextOf,
  NO_ROW,
  useTaskFacts,
} from './facts.ts';
import { Filters, type InStudio } from './filters.tsx';
import { useFolds } from './folds.ts';
import { LeftOver } from './left-over.tsx';
import { type Going, SendBack } from './move-form.tsx';
import { dueOf, pickedOf } from './picked.ts';
import type { BoardInfo, Task } from './place.ts';

/** The row of the board that a task is in. */
const rowOf = ({ lanes }: BoardInfo, { plan }: Task): string =>
  lanes.find(({ task_lane_id }) => task_lane_id === plan.task_lane_id)?.task_lane_id ?? NO_ROW;

/** The rows of the board, which of them are open, and a way to fold them. The one for tasks without a
 * row comes last, where there are any. Whoever looks for something sees only rows that have it. */
function useRows({ board, place, studioId }: InStudio, tasks: readonly Task[]) {
  const texts = useMessages().boardPage;
  const { lane, project, when } = place;
  const looksFor = [when, project, lane].filter((one) => one !== undefined).join(' ');
  const [folds, fold] = useFolds(studioId, looksFor);
  const lanes = lanesOf(board);
  const isLoose = lanes.length === 0 || tasks.some((task) => rowOf(board, task) === NO_ROW);
  const all = isLoose ? [...lanes, [NO_ROW, texts.noRow] as const] : lanes;
  const rows = all
    .map(([id, name]): BoardRow & { count: number } => {
      const own = tasks.filter((task) => rowOf(board, task) === id);
      const late = own.filter((task) => isLate(task, board.today)).length;
      return {
        id,
        name,
        count: own.length,
        sum: texts.tasks(own.length),
        urgent: late === 0 ? undefined : texts.counts.late(late),
        isOpen: folds[id] ?? (own.length > 0 || tasks.length === 0),
      };
    })
    .filter(({ count }) => looksFor === '' || count > 0);
  return { rows, fold };
}

/** The columns of the board. A card can be dragged, or opened and moved there. */
export function Columns(facts: InStudio) {
  const { board, place, whose, openTask } = facts;
  const messages = useMessages();
  const texts = messages.boardPage;
  const moves = useMoves(board);
  const cardOf = useCards(facts, moves);
  const picked = pickedOf(moves.tasks, place, whose).filter(
    ({ state }) => state !== 'backlog' && state !== 'cancelled',
  );
  const shown = dueOf(picked, place.when, board.today);
  const { rows, fold } = useRows(facts, shown);
  const around = useFollowed(moves.follow, shown);
  const isAllOpen = rows.every(({ isOpen: isOne }) => isOne);
  return (
    <>
      <Stack>
        <Filters
          {...facts}
          state="todo"
          more={
            rows.length > 1 && (
              <Button
                quiet
                onPress={() => {
                  fold(
                    rows.map(({ id }) => id),
                    !isAllOpen,
                  );
                }}
              >
                {isAllOpen ? texts.closeRows : texts.openRows}
              </Button>
            )
          }
        />
        <LeftOver board={board} tasks={pickedOf(board.tasks, place, whose)} />
        <Failed failure={moves.failure} />
      </Stack>
      <div ref={around} tabIndex={-1}>
        {rows.length === 0 ? (
          <Note>{texts.noneFit}</Note>
        ) : (
          <Board
            columns={COLUMNS.map((column) => [column, texts.states[column]])}
            rows={rows}
            onFold={(row, isNow) => {
              fold([row], isNow);
            }}
            cards={shown.map(cardOf)}
            onOpen={openTask}
            onDrop={moves.move}
            isBusy={moves.isBusy}
            follow={moves.follow}
            isNamed={board.lanes.length > 0}
          />
        )}
      </div>
      {moves.back !== null && (
        <Dialog title={texts.sendBackOne(moves.back.task.plan.title)} onClose={moves.leave}>
          <SendBack
            {...moves.back}
            onDone={moves.leave}
            cancel={
              <Button quiet onPress={moves.leave}>
                {messages.cancel}
              </Button>
            }
          />
        </Dialog>
      )}
      <Note>
        {texts.howToMove} {texts.recent}
      </Note>
    </>
  );
}

/** A task as a card, with what usually comes next for it as a button. */
function useCards(
  { board, zone, mayApprove }: InStudio,
  { move }: Pick<ReturnType<typeof useMoves>, 'move'>,
): (task: Task) => BoardCard {
  const texts = useMessages().boardPage;
  const factsOf = useTaskFacts(board, zone);
  return (task) => {
    const { task_id: id, plan, state } = task;
    const next = nextOf(task, mayApprove);
    const row = rowOf(board, task);
    return {
      id,
      column: state,
      row,
      title: plan.title,
      isClosed: !isOpen(task),
      next:
        next === null
          ? undefined
          : {
              label: texts[next.say],
              said: `${texts[next.say]}: ${plan.title}`,
              onPress: () => {
                move(id, { row, column: next.to, before: null }, true);
              },
            },
      ...factsOf(task),
    };
  };
}

/** When a card that someone moved with its own button is no longer among those shown, the keyboard
 * stays with the board. */
function useFollowed(follow: string | null, shown: readonly Task[]) {
  const around = useRef<HTMLDivElement>(null);
  const isGone = follow !== null && !shown.some(({ task_id }) => task_id === follow);
  useEffect(() => {
    if (isGone) {
      around.current?.focus({ preventScroll: true });
    }
  }, [isGone]);
  return around;
}

interface Move {
  readonly task: Task;
  readonly place: Place;
  readonly to: Going;
}

/** Shows a card in its new place at once, and back in the old one if the server says no. */
function useMoves(board: BoardInfo) {
  const acting = useAct('/api/v1/tasks/move');
  const [going, setGoing] = useState<Move | null>(null);
  const [follow, setFollow] = useState<string | null>(null);
  const [back, setBack] = useState<Move | null>(null);
  const move = async (id: string, place: Place, byButton: boolean) => {
    const [task, state] = [
      board.tasks.find(({ task_id }) => task_id === id),
      COLUMNS.find((column) => column === place.column),
    ];
    // One after the other: each move needs the version that the one before made.
    if (task === undefined || state === undefined || going !== null) {
      return;
    }
    const { row, before } = place;
    const to = { state, task_lane_id: row === NO_ROW ? null : row, before };
    const next = { task, place, to };
    if (needsReason(task.state, state)) {
      setBack(next);
      return;
    }
    setGoing(next);
    setFollow(byButton ? id : null);
    await acting.act(moveOf(task, to));
    setGoing(null);
    // Once it is where it stays. A card that comes back later must not take the keyboard with it.
    setTimeout(setFollow, 0, null);
  };
  const column = COLUMNS.find((one) => one === going?.place.column);
  return {
    failure: acting.failure,
    isBusy: going !== null,
    follow,
    move: (id: string, place: Place, byButton = false) => void move(id, place, byButton),
    back,
    leave: () => {
      setBack(null);
    },
    tasks:
      going === null || column === undefined
        ? board.tasks
        : moved(board.tasks, going.task.task_id, { ...going.place, column }),
  };
}
