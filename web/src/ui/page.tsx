import { type ReactNode, useEffect, useId, useRef } from 'react';
import style from './page.module.css';

export function Page({
  title,
  wide = false,
  children,
}: {
  title?: string;
  /** For what has columns. Text is easier to read in a narrow page. */
  wide?: boolean;
  children: ReactNode;
}) {
  return (
    <main className={style[wide ? 'wide' : 'page']}>
      {title !== undefined && <h1 className={style['title']}>{title}</h1>}
      {children}
    </main>
  );
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className={style['section']} aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}

export function Facts({ facts }: { facts: readonly (readonly [name: string, value: string])[] }) {
  return (
    <dl className={style['facts']}>
      {facts.map(([name, value]) => (
        <div key={name} className={style['fact']}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

interface ButtonFacts {
  /** Without it, the button sends the form it is in. */
  onPress?: () => void;
  /** For what is not the main thing to do here. */
  quiet?: boolean;
  busy?: boolean;
  /** Read aloud in place of what it shows, where that is not clear alone. Begins the same. */
  said?: string | undefined;
  children: ReactNode;
}

/** A busy one stays in reach of the keyboard, and does nothing. */
export function Button({ onPress, quiet = false, busy = false, said, children }: ButtonFacts) {
  return (
    <button
      type={onPress === undefined ? 'submit' : 'button'}
      className={style[quiet ? 'quiet' : 'button']}
      aria-busy={busy}
      aria-label={said}
      onClick={(event) => {
        if (busy) {
          event.preventDefault();
        } else {
          onPress?.();
        }
      }}
    >
      {children}
    </button>
  );
}

/** Links to the parts of one page. */
export function Tabs({ label, children }: { label: string; children: ReactNode }) {
  return (
    <nav className={style['tabs']} aria-label={label}>
      {children}
    </nav>
  );
}

/** Parts under each other, with space between. */
export function Stack({ children }: { children: ReactNode }) {
  return <div className={style['stack']}>{children}</div>;
}

export function Row({ children }: { children: ReactNode }) {
  return <div className={style['row']}>{children}</div>;
}

export function List({ children }: { children: ReactNode }) {
  return <ul className={style['list']}>{children}</ul>;
}

/** What something is, and what can be done with it. */
export function Item({ children, actions }: { children: ReactNode; actions?: ReactNode }) {
  return (
    <li className={style['item']}>
      <div>{children}</div>
      {actions !== undefined && <Row>{actions}</Row>}
    </li>
  );
}

/** One of a list with much to say. What can be done stands beside it where there is room, or under it. */
export function Entry({ children, actions }: { children: ReactNode; actions: ReactNode }) {
  return (
    <li className={style['entry']}>
      <div>{children}</div>
      <Row>{actions}</Row>
    </li>
  );
}

/** What someone wrote, with its lines and paragraphs. */
export function Prose({ children }: { children: string }) {
  return <p className={style['prose']}>{children}</p>;
}

export function Note({ children }: { children: ReactNode }) {
  return <p className={style['note']}>{children}</p>;
}

export function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className={style['alert']}>
      {children}
    </p>
  );
}

/** Open for as long as it is on the screen. */
export function Dialog({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const place = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const dialog = place.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog
      ref={place}
      className={style['dialog']}
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClose={(event) => {
        // Browsers close it without asking when Escape is pressed often enough.
        if (place.current === null || event.currentTarget.open) {
          return;
        }
        onClose();
        setTimeout(() => {
          if (place.current?.open === false) {
            place.current.showModal();
          }
        });
      }}
    >
      <h2 id={id}>{title}</h2>
      {children}
    </dialog>
  );
}

/** One or two words on how something stands. */
export function Badge({ look, children }: { look?: 'good' | 'bad'; children: ReactNode }) {
  return <span className={style[look ?? 'badge']}>{children}</span>;
}

/** What is typed or copied letter by letter. */
export function Code({ children }: { children: string }) {
  return <code className={style['code']}>{children}</code>;
}
