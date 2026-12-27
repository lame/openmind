import type { ReactNode } from 'react';
import style from './figures.module.css';

/** The numbers of a report, side by side where there is room. */
export function Figures({ children }: { children: ReactNode }) {
  return <dl className={style['figures']}>{children}</dl>;
}

/** What can be done with all of them. */
export function Below({ children }: { children: ReactNode }) {
  return <div className={style['below']}>{children}</div>;
}

/** One number, what it was before, and what it counts. */
export function Figure({
  name,
  value,
  before,
  why,
  children,
}: {
  name: string;
  value: string;
  before?: string | undefined;
  why: string;
  /** The way to what is behind it. */
  children?: ReactNode;
}) {
  return (
    <div className={style['figure']}>
      <dt>{name}</dt>
      <dd className={style['value']}>{value}</dd>
      {before !== undefined && <dd className={style['before']}>{before}</dd>}
      <dd className={style['why']}>{why}</dd>
      {children !== undefined && <dd className={style['more']}>{children}</dd>}
    </div>
  );
}

/** A percentage, with a bar as long as it is. */
export function Share({ percent, text }: { percent: number; text: string }) {
  return (
    <span className={style['share']}>
      <span className={style['track']} aria-hidden="true">
        <span
          className={style['bar']}
          style={{ inlineSize: `${String(Math.min(percent, 100))}%` }}
        />
      </span>
      {text}
    </span>
  );
}
