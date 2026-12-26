import type { ReactNode } from 'react';
import style from './table.module.css';

export interface TableRow {
  readonly id: string;
  readonly cells: readonly ReactNode[];
}

/** The first column names the row. The others hold numbers. */
export function Table({ heads, rows }: { heads: readonly string[]; rows: readonly TableRow[] }) {
  return (
    <div className={style['around']}>
      <table className={style['table']}>
        <thead>
          <tr>
            {heads.map((head) => (
              <th key={head} scope="col">
                {head}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ id, cells: [name, ...others] }) => (
            <tr key={id}>
              <th scope="row">{name}</th>
              {others.map((cell, place) => (
                <td key={heads[place + 1]}>{cell}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
