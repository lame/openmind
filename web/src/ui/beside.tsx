import type { ReactNode } from 'react';
import style from './beside.module.css';

/** Something short, and what takes the rest of the line. Where there is no room, it goes under it. */
export function Beside({ lead, children }: { lead: ReactNode; children: ReactNode }) {
  return lead === undefined ? (
    children
  ) : (
    <div className={style['beside']}>
      <div>{lead}</div>
      <div>{children}</div>
    </div>
  );
}
