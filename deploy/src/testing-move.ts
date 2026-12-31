import type { MoveNewState } from './move-door.ts';
import { addOld, handleOld, setOldMoved } from './testing-move-old.ts';
import { handleNew, placeMove } from './testing-move-new.ts';
import type {
  MoveFakeState,
  MoveReportSetup,
  MoveTarget,
  MoveWhat,
  OldMoveSetup,
} from './testing-move-shared.ts';
import type { AskAnswer, AskRequest } from './world.ts';

export type { MoveReportSetup, MoveTarget, MoveWhat, OldMoveSetup } from './testing-move-shared.ts';

export interface MovingOut {
  readonly side: 'new';
  readonly state: MoveNewState;
  readonly other: string;
  readonly may_be_deleted: boolean;
}

export interface MoveFake {
  setOldMove(setup: OldMoveSetup): void;
  setOldMoved(value: boolean): void;
  silenceNext(what: MoveWhat): void;
  setRehearsalFault(fault: string | null): void;
  setGoingFault(fault: string | null): void;
  setMoveReport(setup: MoveReportSetup): void;
  setMoveEmailCode(code: string): void;
  moveCode(name?: string): string | null;
  moveState(name?: string): string | null;
  setMoveState(name: string, state: MoveNewState): void;
  moveBeginCount(): number;
  moveTakeCount(): number;
  movingOf(name: string): MovingOut | null;
  handleOld(address: string, request: AskRequest): AskAnswer | null | undefined;
  handleNew(action: string, request: AskRequest, target: MoveTarget): AskAnswer | null;
}

type ConfigKey =
  | 'setOldMove'
  | 'setOldMoved'
  | 'silenceNext'
  | 'setRehearsalFault'
  | 'setGoingFault'
  | 'setMoveReport'
  | 'setMoveEmailCode'
  | 'setMoveState';

function configMethods(state: MoveFakeState): Pick<MoveFake, ConfigKey> {
  return {
    setOldMove: (setup) => {
      addOld(state, setup);
    },
    setOldMoved: (value) => {
      setOldMoved(state, value);
    },
    silenceNext: (what) => {
      state.silent.set(what, (state.silent.get(what) ?? 0) + 1);
    },
    setRehearsalFault: (fault) => {
      state.rehearsal_fault = fault;
    },
    setGoingFault: (fault) => {
      state.going_fault = fault;
    },
    setMoveReport: (setup) => {
      state.report = { ...state.report, ...setup };
    },
    setMoveEmailCode: (code) => {
      state.email_code = code;
    },
    setMoveState: (name, next) => {
      placeMove(state, name, next);
    },
  };
}

type QueryKey =
  | 'moveCode'
  | 'moveState'
  | 'moveBeginCount'
  | 'moveTakeCount'
  | 'movingOf'
  | 'handleOld'
  | 'handleNew';

function queryMethods(state: MoveFakeState): Pick<MoveFake, QueryKey> {
  return {
    moveCode: (name = 'openmind') => state.moves.get(name)?.email_code ?? null,
    moveState: (name = 'openmind') => state.moves.get(name)?.state ?? null,
    moveBeginCount: () => state.begins,
    moveTakeCount: () => state.takes,
    movingOf: (name) => {
      const move = state.moves.get(name);
      if (move === undefined) {
        return null;
      }
      return {
        side: 'new',
        state: move.state,
        other: move.from,
        may_be_deleted: false,
      };
    },
    handleOld: (address, request) => handleOld(state, address, request),
    handleNew: (action, request, target) => handleNew(state, action, request, target),
  };
}

/** Makes the made-up old and new sides of a move, with real ticket cryptography. */
export function createMoveFake(): MoveFake {
  const state: MoveFakeState = {
    olds: new Map(),
    moves: new Map(),
    silent: new Map(),
    rehearsal_fault: null,
    going_fault: null,
    report: {},
    email_code: '246810',
    begins: 0,
    takes: 0,
  };
  return { ...configMethods(state), ...queryMethods(state) };
}
