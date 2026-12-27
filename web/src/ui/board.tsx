import { type DragEvent, useState } from 'react';
import style from './board.module.css';

export interface BoardCard {
  readonly id: string;
  readonly column: string;
  readonly row: string;
  readonly title: string;
  /** Under the title, each on its own line. */
  readonly lines: readonly string[];
  /** What should stand out. */
  readonly urgent?: string | undefined;
  /** Nobody has to do anything about it any more. */
  readonly isClosed: boolean;
}

export interface Place {
  readonly column: string;
  readonly row: string;
  /** The card that comes right after. `null` for the end. */
  readonly before: string | null;
}

/** Each is an id and a name. */
type Heads = readonly (readonly [id: string, name: string])[];

interface Facts {
  readonly columns: Heads;
  readonly cards: readonly BoardCard[];
  readonly onOpen: (id: string) => void;
  /** Someone dragged a card there. The page needs another way too, for who cannot drag. */
  readonly onDrop: (id: string, place: Place) => void;
  /** A card is on its way, and no other can be dragged until it is there. */
  readonly isBusy: boolean;
}

/** Columns with cards. With more than one row, each row has its name above it. */
export function Board({ rows, ...facts }: Facts & { rows: Heads }) {
  return (
    <div className={style['around']}>
      {rows.map(([row, name]) => (
        <section key={row} className={style['row']} aria-label={name}>
          {rows.length > 1 && <h2>{name}</h2>}
          <div className={style['columns']}>
            {facts.columns.map(([column, head]) => (
              <Column
                key={column}
                Head={rows.length > 1 ? 'h3' : 'h2'}
                {...facts}
                row={row}
                column={column}
                head={head}
              />
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

const TYPE = 'text/plain';

function Column({
  Head,
  row,
  column,
  head,
  cards,
  onOpen,
  onDrop,
  isBusy,
}: Facts & { Head: 'h2' | 'h3'; row: string; column: string; head: string }) {
  const [isOver, setIsOver] = useState(false);
  const own = cards.filter((card) => card.column === column && card.row === row);
  const drop = (event: DragEvent, before: string | null) => {
    event.preventDefault();
    event.stopPropagation();
    setIsOver(false);
    const id = event.dataTransfer.getData(TYPE);
    // Anything can be dragged here, also from outside.
    if (id !== before && cards.some((card) => card.id === id)) {
      onDrop(id, { row, column, before });
    }
  };
  const allow = (event: DragEvent) => {
    event.preventDefault();
    setIsOver(true);
  };
  return (
    <section aria-label={head}>
      <div
        role="presentation"
        className={style[isOver ? 'over' : 'column']}
        onDragOver={allow}
        onDragLeave={() => {
          setIsOver(false);
        }}
        onDrop={(event) => {
          drop(event, null);
        }}
      >
        <Head className={style['head']}>
          {head} · {own.length}
        </Head>
        <ul role="list">
          {own.map((card) => (
            <li key={card.id}>
              <button
                type="button"
                draggable={!isBusy}
                className={style[card.isClosed ? 'closed' : 'card']}
                onClick={() => {
                  onOpen(card.id);
                }}
                onDragStart={(event) => {
                  event.dataTransfer.setData(TYPE, card.id);
                }}
                onDragOver={allow}
                onDrop={(event) => {
                  drop(event, card.id);
                }}
              >
                <strong>{card.title}</strong>
                {card.urgent !== undefined && (
                  <span className={style['urgent']}>{card.urgent}</span>
                )}
                {card.lines.map((line) => (
                  <span key={line} className={style['line']}>
                    {line}
                  </span>
                ))}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
