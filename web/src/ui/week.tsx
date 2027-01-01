import { type ReactNode, useState } from 'react';
import { Button } from './page.tsx';
import style from './week.module.css';

export interface Card {
  readonly id: string;
  readonly day: string;
  readonly title: string;
  /** Under the title, each on its own line. */
  readonly lines: readonly string[];
  /** It will not be held. */
  readonly isOff: boolean;
  /** Why it stands out from the others, such as that it is the reader's own. */
  readonly mark?: string | undefined;
  readonly onOpen?: () => void;
}

/** Where the days stand side by side, they are a week. Where they stand under each other, they are a
 * list that begins with a day in it, and the last days stand only there. */
export interface ListFrom {
  readonly day: string;
  readonly title: string;
  /** Shows the days of the week before it too, and hides them again. */
  readonly showEarlier: string;
}

/** Of the days that are given, as many stand side by side. */
const WEEK = 7;

/** A week, one day under the other on a phone. `wide` puts them side by side where they fit. */
export function Week({
  title,
  controls,
  days,
  cards,
  pending,
  empty,
  wide = false,
  list,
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
  /** Only with `wide`, for a week that has begun. */
  list?: ListFrom | undefined;
}) {
  const [showsEarlier, setShowsEarlier] = useState(false);
  const isBefore = (day: string) => list !== undefined && day < list.day;
  const shown = days
    .map(([day, name], place) => ({
      day,
      name,
      own: cards.filter((card) => card.day === day),
      only: place >= WEEK ? 'list' : isBefore(day) && !showsEarlier ? 'week' : undefined,
    }))
    .filter(({ own }) => own.length > 0 || empty !== undefined);
  return (
    <>
      <div className={style['head']}>
        {list === undefined || showsEarlier ? (
          <h2>{title}</h2>
        ) : (
          <h2>
            <span data-only="week">{title}</span>
            <span data-only="list">{list.title}</span>
          </h2>
        )}
        {controls}
        {list !== undefined && days.some(([day]) => isBefore(day)) && (
          <div data-only="list">
            <Button
              quiet
              on={showsEarlier}
              onPress={() => {
                setShowsEarlier(!showsEarlier);
              }}
            >
              {list.showEarlier}
            </Button>
          </div>
        )}
      </div>
      {pending}
      <div className={style[wide ? 'wide' : 'week']} hidden={pending !== null}>
        {shown.map(({ day, name, own, only }) => (
          <section key={day} className={style['day']} aria-label={name} data-only={only}>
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
  const { title, lines, isOff, mark, onOpen } = card;
  const look = style[isOff ? 'off' : mark === undefined ? 'card' : 'marked'];
  const inside = (
    <>
      <strong>{title}</strong>
      {mark !== undefined && <em>{mark}</em>}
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
