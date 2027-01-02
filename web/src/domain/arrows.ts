export type Arrow = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown';

const ARROWS: readonly string[] = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'];

export const isArrow = (key: string): key is Arrow => ARROWS.includes(key);

export interface Stop {
  readonly id: string;
  /** From left to right. In a month, every day has its own number, so the day under it is 7 more. */
  readonly column: number;
  /** From top to bottom within a column. */
  readonly at: number;
  /** The head of a column, such as the name of a day. */
  readonly isHead: boolean;
}

const inColumn = (stops: readonly Stop[], column: number): readonly Stop[] =>
  stops
    .map((stop, index) => ({ stop, index }))
    .filter(({ stop }) => stop.column === column)
    .sort((a, b) => a.stop.at - b.stop.at || a.index - b.index)
    .map(({ stop }) => stop);

function stepInColumn(
  arrow: 'ArrowUp' | 'ArrowDown',
  current: Stop,
  stops: readonly Stop[],
  below: number | undefined,
): string | undefined {
  const column = inColumn(stops, current.column);
  const place = column.findIndex((one) => one.id === current.id);
  const down = arrow === 'ArrowDown';
  const beside = column[place + (down ? 1 : -1)];
  if (beside !== undefined) {
    return beside.id;
  }
  if (below === undefined) {
    return undefined;
  }
  const other = inColumn(stops, current.column + (down ? below : -below));
  const target = down ? other[0] : other.at(-1);
  return target?.id;
}

function across(
  arrow: 'ArrowLeft' | 'ArrowRight',
  current: Stop,
  stops: readonly Stop[],
): string | undefined {
  const direction = arrow === 'ArrowRight' ? 1 : -1;
  const same = stops.filter(
    (one) => one.isHead === current.isHead && (one.column - current.column) * direction > 0,
  );
  const near = same.reduce<number | undefined>((best, one) => {
    const apart = Math.abs(one.column - current.column);
    return best === undefined || apart < Math.abs(best - current.column) ? one.column : best;
  }, undefined);
  if (near === undefined) {
    return undefined;
  }
  const byNearness = (best: Stop, one: Stop): Stop =>
    Math.abs(one.at - current.at) < Math.abs(best.at - current.at) ? one : best;
  return inColumn(same, near).reduce(byNearness).id;
}

export function stopAfter(
  arrow: Arrow,
  from: string,
  stops: readonly Stop[],
  below?: number,
): string | undefined {
  const current = stops.find((one) => one.id === from);
  if (current === undefined) {
    return undefined;
  }
  if (arrow === 'ArrowUp' || arrow === 'ArrowDown') {
    return stepInColumn(arrow, current, stops, below);
  }
  return across(arrow, current, stops);
}
