import type { ReactNode } from 'react';
import style from './week.module.css';

export interface Card {
  readonly id: string;
  readonly day: string;
  readonly title: string;
  /** Under the title, each on its own line. */
  readonly lines: readonly string[];
  /** It will not be held. */
  readonly isOff: boolean;
  readonly onOpen?: () => void;
}

/** A week, one day under the other on a phone. `wide` puts them side by side where they fit. */
export function Week({
  title,
  controls,
  days,
  cards,
  pending,
  empty,
  wide = false,
}: {
  title: string;
  controls: ReactNode;
  days: readonly (readonly [day: string, name: string])[];
  cards: readonly Card[];
  /** In place of the days, until they are known. */
  pending: ReactNode;
  /** Said on a day without any. A day is left out where nothing is said. */
  empty?: string;
  wide?: boolean;
}) {
  const shown = days
    .map(([day, name]) => ({
      day,
      name,
      own: cards.filter((card) => card.day === day),
    }))
    .filter(({ own }) => own.length > 0 || empty !== undefined);
  return (
    <>
      <div className={style['head']}>
        <h2>{title}</h2>
        {controls}
      </div>
      {pending}
      <div className={style[wide ? 'wide' : 'week']} hidden={pending !== null}>
        {shown.map(({ day, name, own }) => (
          <section key={day} className={style['day']} aria-label={name}>
            <h3>{name}</h3>
            {own.length === 0 ? (
              <p className={style['empty']}>{empty}</p>
            ) : (
              <ul role="list">
                {own.map((card) => (
                  <li key={card.id}>
                    <CardBox card={card} />
                  </li>
                ))}
              </ul>
            )}
          </section>
        ))}
      </div>
    </>
  );
}

function CardBox({ card }: { card: Card }) {
  const { title, lines, isOff, onOpen } = card;
  const look = style[isOff ? 'off' : 'card'];
  const inside = (
    <>
      <strong>{title}</strong>
      {lines.map((line) => (
        <span key={line}>{line}</span>
      ))}
    </>
  );
  return onOpen === undefined ? (
    <div className={look}>{inside}</div>
  ) : (
    <button type="button" className={look} onClick={onOpen}>
      {inside}
    </button>
  );
}
