import { type DragEvent, type ReactNode, useState } from 'react';
import { Row } from './page.tsx';
import style from './sorted.module.css';

/** A list that people sort by dragging. The page needs buttons too, for who cannot drag. */
export function SortedList({ children }: { children: ReactNode }) {
  return (
    <ul role="list" className={style['list']}>
      {children}
    </ul>
  );
}

/** Takes what is dropped on it, and shows that it would. `null` where it takes nothing now. */
function useDrop(onDrop: (() => void) | null) {
  const [isOver, setIsOver] = useState(false);
  return {
    'data-over': (isOver && onDrop !== null) || undefined,
    onDragOver: (event: DragEvent) => {
      if (onDrop !== null) {
        event.preventDefault();
        setIsOver(true);
      }
    },
    onDragLeave: () => {
      setIsOver(false);
    },
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setIsOver(false);
      onDrop?.();
    },
  };
}

/** The name of a part of the list. What is dropped on it goes to the beginning of that part. */
export function SortedTitle({
  onDrop,
  children,
}: {
  onDrop: (() => void) | null;
  children: ReactNode;
}) {
  return (
    <li className={style['title']} {...useDrop(onDrop)}>
      <h3>{children}</h3>
    </li>
  );
}

/** What is dropped on it goes right before it. */
export function SortedItem({
  id,
  isBusy,
  onDrag,
  onDrop,
  actions,
  children,
}: {
  id: string;
  isBusy: boolean;
  /** Which one is held now. `null` once it is let go. */
  onDrag: (id: string | null) => void;
  onDrop: (() => void) | null;
  actions: ReactNode;
  children: ReactNode;
}) {
  // Only what it says can be dragged. A form that opens from its buttons has text to select.
  return (
    <li className={style['item']} {...useDrop(onDrop)}>
      <div
        role="presentation"
        draggable={!isBusy}
        onDragStart={(event) => {
          event.dataTransfer.setData('text/plain', id);
          onDrag(id);
        }}
        onDragEnd={() => {
          onDrag(null);
        }}
      >
        {children}
      </div>
      <Row>{actions}</Row>
    </li>
  );
}
