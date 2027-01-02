import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { Links } from './links.tsx';
import style from './page.module.css';
import { hasTyped } from './typed-in.ts';
import { useWords } from './words.ts';

interface Around {
  /** Whose pages these are, for the title of the window. */
  readonly name: string;
  /** Told about each page that comes on the screen. */
  readonly onPage?: (main: HTMLElement | null) => void;
}

const AroundPages = createContext<Around>({ name: '' });
export const AroundPagesProvider = AroundPages.Provider;
/** What the page is called, for the parts on it. */
const PageTitle = createContext<string | undefined>(undefined);
const SetPageTitle = createContext<(title: string | undefined) => void>(() => undefined);

/**
 * For a page about one thing, such as a plan, once its name is known. Until then, and where there is
 * no such thing, the page keeps the title it has.
 */
export function usePageTitle(title: string): void {
  const set = useContext(SetPageTitle);
  useLayoutEffect(() => {
    set(title);
    return () => {
      set(undefined);
    };
  }, [set, title]);
}

export function Page({
  title,
  part,
  of,
  back,
  head,
  wide = false,
  fills = false,
  beside,
  children,
}: {
  title?: string;
  /** Which of its tabs is open, for the title of the window. */
  part?: string | undefined;
  /** The page that it is a part of, for the title of the window. */
  of?: string | undefined;
  /** The link to where one came from, above the title. */
  back?: ReactNode;
  /**
   * Stands for the title on the screen, such as links to the pages beside it. `null` where that is
   * further down. Who listens still hears the title.
   */
  head?: ReactNode;
  /** For what has columns. Text is easier to read in a narrow page. */
  wide?: boolean;
  /** It takes the height of the window, and what is long in it scrolls by itself. */
  fills?: boolean;
  /** In short, on the line of the title where there is room. */
  beside?: ReactNode;
  children: ReactNode;
}) {
  const { name, onPage } = useContext(AroundPages);
  const [own, setOwn] = useState<string>();
  const shown = own ?? title;
  const said = [...new Set([own, part, title, of, name])].filter(Boolean).join(' · ');
  useEffect(() => {
    if (said !== '') {
      document.title = said;
    }
  }, [said]);
  return (
    <main
      id="page"
      ref={onPage}
      data-fills={fills || undefined}
      className={style[wide || head !== undefined ? 'wide' : 'page']}
    >
      {back !== undefined && <p className={style['back']}>{back}</p>}
      <TitleLine title={shown} isHeard={head !== undefined} beside={beside} />
      {head}
      <SetPageTitle value={setOwn}>
        <PageTitle value={shown}>
          {/* Always there: with another parent, all that is typed on the page would be gone. */}
          <div className={contentLook(head, wide, fills)}>{children}</div>
        </PageTitle>
      </SetPageTitle>
    </main>
  );
}

const contentLook = (head: ReactNode, wide: boolean, fills: boolean): string | undefined =>
  head === undefined || wide ? (fills ? style['fills'] : undefined) : style['narrow'];

function TitleLine(line: { title: string | undefined; isHeard: boolean; beside: ReactNode }) {
  return (
    line.title !== undefined && (
      <div className={line.isHeard ? undefined : style['head']}>
        <h1 className={style[line.isHeard ? 'heard' : 'title']}>{line.title}</h1>
        {line.beside}
      </div>
    )
  );
}

export function Section({
  title,
  beside,
  children,
}: {
  title: string;
  /** What can be done with all of it, in the line of its title. */
  beside?: ReactNode;
  children: ReactNode;
}) {
  const id = useId();
  // Under the same words as the title of the page, a second heading says nothing. The page may learn
  // its title later, so what is inside stays in the same place, with all that is typed there.
  const isSaid = useContext(PageTitle) === title;
  return (
    <section
      className={style[isSaid ? 'first' : 'section']}
      aria-labelledby={isSaid ? undefined : id}
    >
      {beside === undefined ? (
        !isSaid && <h2 id={id}>{title}</h2>
      ) : (
        <div className={style['heading']}>
          {!isSaid && <h2 id={id}>{title}</h2>}
          <Row>{beside}</Row>
        </div>
      )}
      {children}
    </section>
  );
}

export function Facts({ facts }: { facts: readonly (readonly [name: string, value: string])[] }) {
  return (
    <dl className={style['facts']}>
      {facts.map(([name, value], place) => (
        <div key={place} className={style['fact']}>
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
  /** Looks like a link, such as for the name of something that opens. */
  plain?: boolean;
  busy?: boolean;
  /** It can't do anything now. It stays where it is, so that nobody loses their place. */
  off?: boolean;
  /** Whether it is pressed in, for one that turns something on and off. */
  on?: boolean;
  /** Read aloud in place of what it shows, where that is not clear alone. Begins the same. */
  said?: string | undefined;
  children: ReactNode;
}

/** A busy one stays in reach of the keyboard, and does nothing. */
export function Button({
  onPress,
  quiet = false,
  busy = false,
  plain = false,
  off = false,
  on,
  said,
  children,
}: ButtonFacts) {
  return (
    <button
      type={onPress === undefined ? 'submit' : 'button'}
      className={style[plain ? 'plain' : quiet ? 'quiet' : 'button']}
      aria-busy={busy}
      aria-disabled={off || undefined}
      aria-pressed={on}
      aria-label={said}
      onClick={(event) => {
        if (busy || off) {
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

/** In the line of the title, with the page that is open as its title: the pages beside it. */
export function TitleTabs({ label, children }: { label: string; children: ReactNode }) {
  return (
    <nav className={style['titleTabs']} aria-label={label}>
      {children}
    </nav>
  );
}

/** To what comes before or after, such as another day. The arrow is enough for who sees it. */
export function StepTo({
  to,
  said,
  off = false,
  onPress,
}: {
  to: 'before' | 'after';
  said: string;
  /** It can't do anything now. It stays where it is, so that nobody loses their place. */
  off?: boolean;
  onPress: () => void;
}) {
  return (
    <button
      type="button"
      className={style[to]}
      aria-label={said}
      title={said}
      aria-disabled={off || undefined}
      onClick={(event) => {
        if (off) {
          event.preventDefault();
        } else {
          onPress();
        }
      }}
    />
  );
}

/** Links to the parts of one page. Where there are many, `open` says which one is shown. */
export function Tabs({
  label,
  open,
  children,
}: {
  label: string;
  open?: string | undefined;
  children: ReactNode;
}) {
  return (
    <Links label={label} folded={open ?? label} look={style['tabs']} most={3}>
      {children}
    </Links>
  );
}

/** Parts under each other, with space between. */
export function Stack({ children }: { children: ReactNode }) {
  return <div className={style['stack']}>{children}</div>;
}

export function Row({ children }: { children: ReactNode }) {
  return <div className={style['row']}>{children}</div>;
}

/** A field to find something, and beside it what else one comes for. */
export function FindRow({ children, more }: { children: ReactNode; more: ReactNode }) {
  return (
    <div className={style['find']}>
      <div>{children}</div>
      {more}
    </div>
  );
}

export function List({ children }: { children: ReactNode }) {
  return (
    <ul role="list" className={style['list']}>
      {children}
    </ul>
  );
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

/** A link that stands alone, to where one goes from here. A finger needs more room than a mouse. */
export function Onward({ children }: { children: ReactNode }) {
  return <p className={style['onward']}>{children}</p>;
}

/** What someone wrote, with its lines and paragraphs. */
export function Prose({ children }: { children: string }) {
  return <p className={style['prose']}>{children}</p>;
}

/** `urgent` is for what should stand out. */
export function Note({ urgent = false, children }: { urgent?: boolean; children: ReactNode }) {
  return <p className={style[urgent ? 'urgent' : 'note']}>{children}</p>;
}

/** Inside of a line, for what should stand out. */
export function Urgent({ children }: { children: ReactNode }) {
  return <strong className={style['urgent']}>{children}</strong>;
}

export function Alert({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className={style['alert']}>
      {children}
    </p>
  );
}

/** Asked once, before what someone typed is gone. */
export function Losing({
  onStay,
  onBack,
  onLeave,
}: {
  onStay: () => void;
  /** Someone went back to a field by themselves. The next Escape asks again. */
  onBack: () => void;
  onLeave: () => void;
}) {
  const words = useWords();
  const place = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    place.current?.querySelector('button')?.focus();
  }, []);
  useEffect(() => {
    const dialog = place.current?.closest<HTMLElement>('dialog, aside');
    const onFocus = ({ target }: FocusEvent) => {
      if (target instanceof Node && place.current?.contains(target) === false) {
        onBack();
      }
    };
    dialog?.addEventListener('focusin', onFocus);
    return () => dialog?.removeEventListener('focusin', onFocus);
  }, [onBack]);
  return (
    <div ref={place} className={style['losing']}>
      <Alert>{words.typed}</Alert>
      <Row>
        <Button onPress={onStay}>{words.keepOn}</Button>
        <Button quiet onPress={onLeave}>
          {words.closeAnyway}
        </Button>
      </Row>
    </div>
  );
}

/** Whether someone is in the middle of something that stands over the page. */
export const isDialogOpen = (): boolean => document.querySelector('dialog[open]') !== null;

/** Open for as long as it is on the screen. */
export function Dialog({
  title,
  isChanged = false,
  isHeld = false,
  onClose,
  children,
}: {
  title: string;
  /** Something was changed that no field of it shows, so Escape asks first. */
  isChanged?: boolean;
  /** Something goes on that closing would not end, such as a card reader that waits for a card. */
  isHeld?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const place = useRef<HTMLDialogElement>(null);
  const id = useId();
  // Where the person was when they pressed Escape over something that is not saved.
  const [losing, setLosing] = useState<Element | null>(null);
  const forget = useCallback(() => {
    setLosing(null);
  }, []);
  // Before the browser takes it off the screen. Later, it could not give the focus back.
  const isLeaving = useRef(false);
  useLayoutEffect(() => {
    const dialog = place.current;
    isLeaving.current = false;
    dialog?.showModal();
    return () => {
      isLeaving.current = true;
      dialog?.close();
    };
  }, []);
  return (
    <dialog
      ref={place}
      className={style['dialog']}
      aria-labelledby={id}
      onCancel={(event) => {
        // A field for files says this too, when nobody chose one.
        if (event.target !== event.currentTarget) {
          return;
        }
        event.preventDefault();
        if (isHeld) {
          return;
        }
        if (losing === null && (isChanged || hasTyped(event.currentTarget))) {
          setLosing(document.activeElement);
        } else {
          setLosing(null);
          onClose();
        }
      }}
      onClose={(event) => {
        // Browsers close it without asking when Escape is pressed often enough.
        if (isLeaving.current || place.current === null || event.currentTarget.open) {
          return;
        }
        if (!isHeld) {
          onClose();
        }
        setTimeout(() => {
          if (place.current?.open === false) {
            place.current.showModal();
          }
        });
      }}
    >
      <h2 id={id}>{title}</h2>
      {losing !== null && (
        <Losing
          onStay={() => {
            setLosing(null);
            if (losing instanceof HTMLElement) {
              losing.focus();
            }
          }}
          onBack={forget}
          onLeave={() => {
            setLosing(null);
            onClose();
          }}
        />
      )}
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
