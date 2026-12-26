import type { Took } from './traffic.ts';

/** The targets of docs/design/07-frontend.md, for 95 of 100 requests. */
const READS_WITHIN = 150;
const WRITES_WITHIN = 250;

const at = (sorted: readonly number[], share: number): number =>
  sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;

const line = (name: string, took: readonly Took[]): string => {
  const times = took.map(({ ms }) => ms).sort((a, b) => a - b);
  const figures = [0.5, 0.95, 0.99, 1].map((share) => at(times, share).toFixed(0).padStart(7));
  return `${name.padEnd(16)}${String(took.length).padStart(8)}${figures.join('')}`;
};

/** When the backup was asked for and ready, and when its trial was asked for and over, in milliseconds from the start. */
interface Upkeep {
  readonly askedAt: number;
  readonly madeAt: number;
  readonly askedAgainAt: number;
  readonly triedAt: number;
}

/** Prints how long the answers took, and fails the run when they took too long. */
export function report(took: readonly Took[], when: Upkeep, say: (text: string) => void): void {
  say(`${'milliseconds'.padEnd(16)}${'count'.padStart(8)}    50%    95%    99%   most`);
  for (const kind of new Set(took.map((one) => one.kind))) {
    say(
      line(
        kind,
        took.filter((one) => one.kind === kind),
      ),
    );
  }
  const reads = took.filter(({ isWrite }) => !isWrite);
  const writes = took.filter(({ isWrite }) => isWrite);
  say(line('all reads', reads));
  say(line('all writes', writes));
  const { askedAt, madeAt, askedAgainAt, triedAt } = when;
  const between = (from: number, to: number) => took.filter(({ at }) => at >= from && at < to);
  say(line('during backup', between(askedAt - 1_000, madeAt)));
  say(line('after backup', between(madeAt, askedAgainAt)));
  say(line('during trial', between(askedAgainAt, triedAt)));
  say(line('all other time', [...between(0, askedAt - 1_000), ...between(triedAt, Infinity)]));
  const statuses = Map.groupBy(took, ({ kind, status }) => `${kind} ${String(status)}`);
  const odd = [...statuses].filter(([name]) => !name.endsWith(' 200'));
  say(odd.map(([name, ones]) => `${name}: ${String(ones.length)}`).join(', '));
  const slowest = (ones: readonly Took[]) =>
    at(
      ones.map(({ ms }) => ms).sort((a, b) => a - b),
      0.95,
    );
  const isFast = slowest(reads) <= READS_WITHIN && slowest(writes) <= WRITES_WITHIN;
  const isBroken = took.some(({ status }) => status >= 500);
  say(isFast && !isBroken ? 'The targets are met.' : 'The targets are missed.');
  process.exitCode = isFast && !isBroken ? 0 : 1;
}
