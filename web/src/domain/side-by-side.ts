export interface Span {
  readonly from: number;
  readonly to: number;
}

export interface Lane {
  readonly lane: number;
  readonly lanes: number;
}

interface Placed {
  readonly at: number;
  readonly lane: number;
}

const byStart = (a: Span, b: Span): number => a.from - b.from || b.to - a.to;

const freeLane = (ends: readonly number[], from: number): number => {
  const lane = ends.findIndex((end) => end <= from);
  return lane === -1 ? ends.length : lane;
};

/** Where sessions at the same time stand, in the order that they were given. */
export function sideBySide(spans: readonly Span[]): readonly Lane[] {
  const order = spans
    .map((span, at) => ({ span, at }))
    .sort((a, b) => byStart(a.span, b.span) || a.at - b.at);
  const answers = spans.map((): Lane => ({ lane: 0, lanes: 0 }));
  let ends: number[] = [];
  let group: Placed[] = [];
  let groupEnd = -Infinity;
  const closeGroup = (): void => {
    for (const one of group) {
      answers[one.at] = { lane: one.lane, lanes: ends.length };
    }
    ends = [];
    group = [];
    groupEnd = -Infinity;
  };
  for (const { span, at } of order) {
    if (span.from >= groupEnd) {
      closeGroup();
    }
    const lane = freeLane(ends, span.from);
    ends[lane] = span.to;
    group.push({ at, lane });
    groupEnd = Math.max(groupEnd, span.to);
  }
  closeGroup();
  return answers;
}
