import {
  type DragEvent,
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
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
  /** What usually comes next for it, as a button on the card. */
  readonly next?: Next | undefined;
}

interface Next {
  readonly label: string;
  /** With the name of the card, for whoever hears it. Begins the same. */
  readonly said: string;
  readonly onPress: () => void;
}

export interface Place {
  readonly column: string;
  readonly row: string;
  /** The card that comes right after. `null` for the end. */
  readonly before: string | null;
}

export interface BoardRow {
  readonly id: string;
  readonly name: string;
  /** How much is in it, in words. */
  readonly sum: string;
  /** What should stand out, also while the row is closed. */
  readonly urgent?: string | undefined;
  readonly isOpen: boolean;
}

/** Each is an id and a name. */
type Heads = readonly (readonly [id: string, name: string])[];

interface Facts {
  readonly columns: Heads;
  readonly cards: readonly BoardCard[];
  readonly onOpen: (id: string) => void;
  /** Someone dragged a card there. The page needs another way too, for who cannot drag. */
  readonly onDrop: (id: string, place: Place) => void;
  /** A card is on its way, and no other can be moved until it is there. */
  readonly isBusy: boolean;
  /** The card that was moved with its own button, so that the keyboard goes with it. */
  readonly follow: string | null;
}

/** Columns with cards. Where rows have names, each has its own above it, which folds it. */
export function Board({
  rows,
  isNamed,
  onFold,
  ...facts
}: Facts & {
  rows: readonly BoardRow[];
  /** Without it, the only row has no name to show. */
  isNamed: boolean;
  onFold: (row: string, isOpen: boolean) => void;
}) {
  return (
    <div className={style['around']}>
      {rows.map((row) => {
        const columns = (
          <div className={style['columns']}>
            {facts.columns.map(([column, head]) => (
              <Column
                key={column}
                Head={isNamed ? 'h3' : 'h2'}
                {...facts}
                row={row.id}
                column={column}
                head={head}
              />
            ))}
          </div>
        );
        return (
          <section key={row.id} className={style['row']} aria-label={row.name}>
            {isNamed ? (
              <Folded
                row={row}
                onFold={(isOpen) => {
                  onFold(row.id, isOpen);
                }}
              >
                {columns}
              </Folded>
            ) : (
              columns
            )}
          </section>
        );
      })}
    </div>
  );
}

/** How long a card is held over the name of a closed row until the row opens. */
const HOLD = 400;

/** The name of a row, and what is in it while it is open. A search in the page finds a closed one. */
function Folded({
  row: { name, sum, urgent, isOpen },
  onFold,
  children,
}: {
  row: BoardRow;
  onFold: (isOpen: boolean) => void;
  children: ReactNode;
}) {
  const id = useId();
  const inside = useRef<HTMLDivElement>(null);
  const waiting = useRef(0);
  const fold = useRef(onFold);
  useEffect(() => {
    fold.current = onFold;
  }, [onFold]);
  useLayoutEffect(() => {
    // React knows only hidden or not.
    if (isOpen) {
      inside.current?.removeAttribute('hidden');
    } else {
      inside.current?.setAttribute('hidden', 'until-found');
    }
  }, [isOpen]);
  useEffect(() => {
    const place = inside.current;
    const found = () => {
      fold.current(true);
    };
    place?.addEventListener('beforematch', found);
    return () => {
      place?.removeEventListener('beforematch', found);
      window.clearTimeout(waiting.current);
    };
  }, []);
  const leave = () => {
    window.clearTimeout(waiting.current);
  };
  return (
    <>
      <h2>
        <button
          type="button"
          className={style['fold']}
          aria-expanded={isOpen}
          aria-controls={id}
          onClick={() => {
            onFold(!isOpen);
          }}
          onDragEnter={() => {
            leave();
            waiting.current = isOpen ? 0 : window.setTimeout(onFold, HOLD, true);
          }}
          onDragLeave={leave}
        >
          <span>{name}</span> <span className={style['line']}>{sum}</span>{' '}
          {urgent !== undefined && <span className={style['urgent']}>{urgent}</span>}
        </button>
      </h2>
      <div ref={inside} id={id}>
        {children}
      </div>
    </>
  );
}

const TYPE = 'text/plain';

function Column({
  Head,
  row,
  column,
  head,
  cards,
  onDrop,
  ...facts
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
            <Card key={card.id} {...facts} card={card} onOver={allow} onDrop={drop} />
          ))}
        </ul>
      </div>
    </section>
  );
}

function Card({
  card: { id, title, urgent, lines, isClosed, next },
  onOpen,
  onOver,
  onDrop,
  isBusy,
  follow,
}: Pick<Facts, 'onOpen' | 'isBusy' | 'follow'> & {
  card: BoardCard;
  onOver: (event: DragEvent) => void;
  onDrop: (event: DragEvent, before: string) => void;
}) {
  const opens = useRef<HTMLButtonElement>(null);
  const [isFollowed] = useState(follow === id);
  useEffect(() => {
    if (isFollowed) {
      const button = opens.current;
      button?.focus({ preventScroll: true });
      // Whoever pressed it with a finger stays where they are.
      if (button?.matches(':focus-visible') === true) {
        button.scrollIntoView({ block: 'nearest' });
      }
    }
  }, [isFollowed]);
  return (
    <li>
      <div
        role="presentation"
        className={style[isClosed ? 'closed' : 'card']}
        onDragOver={onOver}
        onDrop={(event) => {
          onDrop(event, id);
        }}
      >
        <button
          ref={opens}
          type="button"
          draggable={!isBusy}
          className={style['opens']}
          onClick={() => {
            onOpen(id);
          }}
          onDragStart={(event) => {
            event.dataTransfer.setData(TYPE, id);
          }}
        >
          <strong>{title}</strong>
          {urgent !== undefined && <span className={style['urgent']}>{urgent}</span>}
          {lines.map((line) => (
            <span key={line} className={style['line']}>
              {line}
            </span>
          ))}
        </button>
        {next !== undefined && (
          <button
            type="button"
            className={style['next']}
            aria-label={next.said}
            aria-disabled={isBusy || undefined}
            onClick={() => {
              if (!isBusy) {
                next.onPress();
              }
            }}
          >
            {next.label}
          </button>
        )}
      </div>
    </li>
  );
}
