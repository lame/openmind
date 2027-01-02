import type { ReactNode } from 'react';
import style from './open-line.module.css';

/** One of a list, opened by a press anywhere on the line. `link` is the only thing in it to press. */
export function OpenLine({
  face,
  link,
  about,
  facts,
}: {
  link: ReactNode;
  /** What they look like, before the name. */
  face?: ReactNode;
  /** Under the name, to tell two of one name apart. */
  about: string;
  /** What one wants to know without opening it. Beside the name where there is room. */
  facts: readonly string[];
}) {
  return (
    <li className={style['line']}>
      <div className={style['who']}>
        {face}
        <div>
          {link}
          {about !== '' && <p className={style['quiet']}>{about}</p>}
        </div>
      </div>
      {facts.length > 0 && (
        <div>
          {facts.map((fact, place) => (
            <p key={place} className={place === 0 ? undefined : style['quiet']}>
              {fact}
            </p>
          ))}
        </div>
      )}
    </li>
  );
}
