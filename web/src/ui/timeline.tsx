import type { ReactNode } from 'react';
import style from './timeline.module.css';

/** Where something begins and ends on the line, from 0 to 1. */
export interface Span {
  readonly from: number;
  readonly to: number;
}

export interface Line {
  readonly id: string;
  /** What it is, and when, in words. The bar only shows it again. */
  readonly name: ReactNode;
  readonly bar: Span | null;
  readonly look: 'whole' | 'part' | 'done' | 'late';
}

const percent = (part: number): string => `${String(Math.round(part * 10_000) / 100)}%`;

/** What stands beside bars on one line of time. `marks` are the weeks, `now` is today. */
export function Lines({
  label,
  marks,
  now,
  lines,
}: {
  label: string;
  marks: readonly (readonly [at: number, name: string])[];
  now: number | null;
  lines: readonly Line[];
}) {
  return (
    <div className={style['lines']}>
      <div className={style['line']} aria-hidden="true">
        <span />
        <div className={style['marks']}>
          {marks.map(([at, name]) => (
            <span key={name} style={{ insetInlineStart: percent(at) }}>
              {name}
            </span>
          ))}
        </div>
      </div>
      <ul role="list" aria-label={label}>
        {lines.map(({ id, name, bar, look }) => (
          <li key={id} className={style['line']} data-look={look}>
            <div>{name}</div>
            <div className={style['track']} aria-hidden="true">
              {now !== null && (
                <span className={style['now']} style={{ insetInlineStart: percent(now) }} />
              )}
              {bar !== null && (
                <span
                  className={style['bar']}
                  style={{
                    insetInlineStart: percent(bar.from),
                    inlineSize: percent(bar.to - bar.from),
                  }}
                />
              )}
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
