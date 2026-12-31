import { useContext, useState } from 'react';
import { type Failure, isMoving, isPassing, type Outcome } from './client.ts';
import { Confirmation, needed } from './hooks.ts';

/** One page of something long, and where the next one begins. */
export interface Page<Row> {
  readonly rows: readonly Row[];
  /** The names of the columns, if it has any. */
  readonly headers?: readonly string[];
  readonly next?: string | null;
}

/** What becomes one file. */
export interface Piece<Row> {
  readonly rows: readonly Row[];
  readonly headers: readonly string[];
  /** The first one is 1. */
  readonly count: number;
}

type ReadPage<Row> = (after: string | null) => Promise<Outcome<Page<Row>>>;

/** So many tries with a pause that doubles, before it is said that it does not work. */
const TRIES = 6;
const FIRST_PAUSE_MS = 500;

const pause = (ms: number): Promise<void> =>
  new Promise((goOn) => {
    setTimeout(goOn, ms);
  });

async function persist<T>(read: () => Promise<Outcome<T>>): Promise<Outcome<T>> {
  let outcome = await read();
  for (let tried = 1; tried < TRIES && isPassing(outcome) && !isMoving(outcome); tried += 1) {
    await pause(FIRST_PAUSE_MS * 2 ** (tried - 1));
    outcome = await read();
  }
  return outcome;
}

/**
 * Reads something far too long for the screen, page by page, and hands it on in pieces of at least
 * `most` rows, so that this device never holds all of it at once.
 */
export function useReadAll() {
  const confirm = useContext(Confirmation);
  const [state, setState] = useState<{ read: number | null; failure?: Failure }>({ read: null });

  async function page<Row>(read: () => Promise<Outcome<Page<Row>>>): Promise<Outcome<Page<Row>>> {
    const outcome = await persist(read);
    const needs = needed(outcome);
    return needs !== null && (await confirm(needs)) ? persist(read) : outcome;
  }

  async function readAll<Row>(
    read: ReadPage<Row>,
    most: number,
    hand: (piece: Piece<Row>) => void,
  ): Promise<void> {
    let after: string | null = null;
    let held: Row[] = [];
    let pieces = 0;
    let count = 0;
    setState({ read: 0 });
    do {
      const at: string | null = after;
      const outcome: Outcome<Page<Row>> = await page<Row>(() => read(at));
      if (outcome.type !== 'ok') {
        setState({ read: null, failure: outcome });
        return;
      }
      const { rows, headers = [] } = outcome.value;
      const next: string | null = outcome.value.next ?? null;
      held = held.concat(rows);
      count += rows.length;
      setState({ read: count });
      after = next;
      const isEnough = next === null ? held.length > 0 || pieces === 0 : held.length >= most;
      if (isEnough) {
        pieces += 1;
        hand({ rows: held, headers, count: pieces });
        held = [];
      }
    } while (after !== null);
    setState({ read: null });
  }
  return { readAll, read: state.read, failure: state.failure };
}
