/** Long enough that a mouse on its way to something else opens nothing. */
const TO_OPEN = 120;
/** Long enough to go from the word to its list, also across a corner. */
const TO_CLOSE = 250;
/** Between a list and the edge of the screen. */
const EDGE = 16;

/** Whether the style alone puts a list beside what it belongs to. */
const isPlacedByStyle = (): boolean =>
  typeof CSS !== 'undefined' && CSS.supports('anchor-scope', '--fold');

/** An older browser would open it in the middle of the screen. */
function place(around: HTMLElement, list: HTMLElement): void {
  const at = around.getBoundingClientRect();
  const [width, height] = [window.innerWidth, window.innerHeight];
  const left = Math.max(0, Math.min(at.left, width - list.offsetWidth - EDGE));
  const isBelow = height - at.bottom > at.top;
  const [top, bottom] = isBelow ? [`${at.bottom}px`, 'auto'] : ['auto', `${height - at.top}px`];
  list.style.inset = `${top} auto ${bottom} ${left}px`;
  list.style.maxHeight = `${Math.max(height - at.bottom, at.top) - EDGE}px`;
  list.style.margin = '0';
}

interface Folding {
  readonly around: HTMLElement;
  readonly button: HTMLButtonElement;
  readonly list: HTMLElement;
  /** A mouse looks into the list by standing on what is around it. */
  readonly looks: boolean;
}

const isOpen = (list: HTMLElement): boolean => list.matches(':popover-open');

const close = (list: HTMLElement): void => {
  if (isOpen(list)) {
    list.hidePopover();
  }
};

/** The keyboard is in another list, which would close under it. */
const isInOther = (list: HTMLElement): boolean => {
  const at = document.activeElement?.closest<HTMLElement>('[popover]') ?? null;
  return at !== null && at !== list && isOpen(at);
};

/** Opened by a mouse that only stands there, and closed when it goes. A press keeps it open. */
function look({ around, button, list }: Folding, { signal }: AbortController): void {
  let isLook = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = () => {
    clearTimeout(timer);
  };
  const keep = () => {
    isLook = false;
  };
  // The keyboard is somewhere else, and has its own use for Escape there.
  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && isLook && isOpen(list)) {
      event.preventDefault();
      event.stopPropagation();
      close(list);
    }
  };
  document.addEventListener('keydown', onKey, { signal, capture: true });
  around.addEventListener(
    'pointerenter',
    ({ pointerType }) => {
      stop();
      if (pointerType === 'mouse') {
        timer = setTimeout(() => {
          if (!isOpen(list) && !isInOther(list)) {
            isLook = true;
            list.showPopover({ source: button });
          }
        }, TO_OPEN);
      }
    },
    { signal },
  );
  around.addEventListener(
    'pointerleave',
    () => {
      stop();
      timer = setTimeout(() => {
        if (isLook) {
          close(list);
        }
      }, TO_CLOSE);
    },
    { signal },
  );
  // Whoever presses knows where they go. Nothing opens under their hand any more.
  around.addEventListener('pointerdown', stop, { signal });
  button.addEventListener(
    'click',
    (event) => {
      if (isLook && isOpen(list)) {
        event.preventDefault();
      }
      keep();
    },
    { signal },
  );
  list.addEventListener('focusin', keep, { signal });
  signal.addEventListener('abort', stop);
}

/**
 * What the browser does not do by itself for a list that folds down from a button: a mouse may look
 * into it, and it closes behind whoever goes on. Answers how to stop.
 */
export function foldDown(folding: Folding): () => void {
  const { around, list, looks } = folding;
  const ends = new AbortController();
  const { signal } = ends;
  if (looks) {
    look(folding, ends);
  }
  const onClick = ({ target }: Event) => {
    if (target instanceof Element && target.closest('a') !== null) {
      close(list);
    }
  };
  const onLeave = ({ relatedTarget }: FocusEvent) => {
    if (relatedTarget instanceof Node && !around.contains(relatedTarget)) {
      close(list);
    }
  };
  const onToggle = () => {
    if (isOpen(list) && !isPlacedByStyle()) {
      place(around, list);
    }
  };
  list.addEventListener('click', onClick, { signal });
  around.addEventListener('focusout', onLeave, { signal });
  list.addEventListener('toggle', onToggle, { signal });
  return () => {
    ends.abort();
  };
}
