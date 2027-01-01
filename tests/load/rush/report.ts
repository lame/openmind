import { line } from '../report.ts';
import type { Waited } from './asking.ts';
import type { Found } from './check.ts';

/** The target of docs/design/07-frontend.md for a booking, for 95 of 100. */
const BOOKING_WITHIN = 250;
/** A second is what people wait without thinking that something is wrong. */
const LONGEST_WAIT = 1_000;

export interface Outcome {
  readonly name: string;
  readonly people: number;
  /** Each of them paid once with a card. */
  readonly buyers: number;
  readonly waited: readonly Waited[];
  readonly found: Found;
  readonly notes: readonly string[];
}

const share = (times: readonly number[], part: number): number => {
  const sorted = times.toSorted((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * part))] ?? 0;
};

const times = (waited: readonly Waited[], kind: string): readonly number[] =>
  waited.filter((one) => one.kind === kind).map(({ ms }) => ms);

/**
 * When no is right: the class is full, they have another class then from their made-up past, and the
 * card was typed in already.
 */
const isRightNo = ({ kind, code }: Waited): boolean =>
  code === 'session_full' ||
  code === 'booked_elsewhere' ||
  (kind === 'online: card' && code === 'wrong_moment');
const isBroken = (one: Waited): boolean => one.status !== 200 && !isRightNo(one);

/** The longest time in which nobody got an answer. */
const standstill = (waited: readonly Waited[]): number => {
  const ends = [0, ...waited.map(({ at, ms }) => at + ms)].toSorted((a, b) => a - b);
  return Math.max(0, ...ends.slice(1).map((end, before) => end - (ends[before] ?? 0)));
};

/** The busiest second: how many requests were answered in it. */
const mostASecond = (waited: readonly Waited[]): number => {
  const seconds = Map.groupBy(waited, ({ at, ms }) => Math.floor((at + ms) / 1_000));
  return Math.max(0, ...[...seconds.values()].map((ones) => ones.length));
};

export function tell({ name, people, waited, found, notes }: Outcome, say: (text: string) => void) {
  say(`\n## ${name}: ${String(people)} people`);
  say(`${'milliseconds'.padEnd(24)}count    50%    95%    99%   most`);
  const own = waited.filter(({ kind }) => kind !== 'check' && kind !== 'look at backups');
  for (const [kind, ones] of Map.groupBy(own, (one) => one.kind)) {
    say(line(kind.padEnd(21), ones));
  }
  say(
    `Places taken: ${String(found.booked)} in ${String(found.fullClasses)} full classes and others. In line: ${String(found.waiting)}. Answers in the busiest second: ${String(mostASecond(own))}.`,
  );
  const odd = Map.groupBy(
    own.filter(({ status }) => status !== 200),
    ({ kind, status, code }) => `${kind} ${String(status)} ${String(code)}`,
  );
  say([...odd].map(([what, ones]) => `${what}: ${String(ones.length)}`).join(', '));
  for (const text of [...notes, ...found.wrongs.map((wrong) => `WRONG: ${wrong}`)]) {
    say(text);
  }
}

/** One line for each rush, for the table in the design. */
export function summary(outcomes: readonly Outcome[], say: (text: string) => void): void {
  say(
    '\n| Rush | People | Booking: half | 95 of 100 | The last | The simplest request | Standstill | Broken | Wrong |',
  );
  say('|---|---|---|---|---|---|---|---|---|');
  for (const { name, people, waited, found } of outcomes) {
    const booking = times(waited, 'book a place');
    const figures = [
      share(booking, 0.5),
      share(booking, 0.95),
      share(booking, 1),
      share(times(waited, 'pulse'), 1),
      standstill(waited),
    ].map((ms) => `${ms.toFixed(0)} ms`);
    const counts = [waited.filter(isBroken).length, found.wrongs.length];
    say(`| ${[name, people, ...figures, ...counts].map(String).join(' | ')} |`);
  }
}

/** Fails the run when anything is wrong or broken. `charges` are those that the provider of cards has. */
export function judge(
  outcomes: readonly Outcome[],
  charges: readonly number[] | null,
  say: (text: string) => void,
): void {
  const buyers = outcomes.reduce((sum, one) => sum + one.buyers, 0);
  const isCharged = charges === null || charges.length === buyers;
  if (charges !== null) {
    say(`The provider of cards has ${String(charges.length)} charges of ${String(buyers)} people.`);
  }
  const isRight =
    isCharged &&
    outcomes.every(({ found, waited }) => found.wrongs.length === 0 && !waited.some(isBroken));
  const slow = outcomes.filter(({ waited }) => {
    const booking = times(waited, 'book a place');
    return share(booking, 0.95) > BOOKING_WITHIN || share(booking, 1) > LONGEST_WAIT;
  });
  say(
    isRight
      ? 'No class was oversold, nobody paid twice, and no request broke.'
      : 'SOMETHING IS WRONG. See above.',
  );
  say(
    `Bookings took too long in: ${slow.map(({ name, people }) => `${name} (${String(people)})`).join(', ') || 'none'}.`,
  );
  // Said, and not a failure of the rush.
  const without = outcomes.filter(({ notes }) => notes.some((text) => !text.includes('checked')));
  say(`Backups that were not made: ${String(without.length)}.`);
  process.exitCode = isRight ? 0 : 1;
}
