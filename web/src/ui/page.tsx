import { type ReactNode, useEffect, useId, useRef } from 'react';
import style from './page.module.css';

export function Page({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <main className={style['page']}>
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
  children: ReactNode;
}

/** A busy one stays in reach of the keyboard, and does nothing. */
export function Button({ onPress, quiet = false, busy = false, children }: ButtonFacts) {
  return (
    <button
      type={onPress === undefined ? 'submit' : 'button'}
      className={style[quiet ? 'quiet' : 'button']}
      aria-busy={busy}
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
    >
      <h2 id={id}>{title}</h2>
      {children}
    </dialog>
  );
}
