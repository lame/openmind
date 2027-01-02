import { type RefObject, useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import type { Found, Mistake } from '../domain/rules/rules.ts';
import { type Typed, typed } from '../domain/typed.ts';

/** What can't be sent as it is typed now, whether it is time to say so or not. */
export type Check = (typed: Typed) => readonly Found[];

/** The fields that stand for one of the server's, where the names differ. */
export type Marks = Readonly<Record<string, readonly string[]>>;

export type Mistakes = ReadonlyMap<string, Mistake>;

const NONE: Mistakes = new Map();

const fieldsIn = (form: HTMLFormElement): readonly Element[] => [...form.elements];

/** `a.b.c`, `a.b`, `a`. */
const beginnings = (field: string): string[] => {
  const parts = field.split('.');
  return parts.map((_, at) => parts.slice(0, parts.length - at).join('.'));
};

/** The one name that ends like this one: `title` or `task.title` for `plan.title`. */
function endingLike(field: string, names: readonly string[]): string[] {
  const parts = field.split('.');
  for (let at = 1; at < parts.length; at += 1) {
    const end = parts.slice(at).join('.');
    const same = names.filter((name) => name === end || name.endsWith(`.${end}`));
    if (same.length > 0) {
      return same.length === 1 ? same : [];
    }
  }
  return [];
}

/** The fields of a form that show what is wrong with one of the server's. None, if it has no field. */
export function placesOf(
  { field, exact = field }: { readonly field: string; readonly exact?: string },
  names: readonly string[],
  marks: Marks,
): readonly string[] {
  const marked = (name: string) => (marks[name] ?? []).filter((one) => names.includes(one));
  const own = [exact, field].filter((name) => names.includes(name)).slice(0, 1);
  const ways = [
    marked(field),
    own,
    endingLike(exact, names),
    endingLike(field, names),
    ...beginnings(field).map((name) => (names.includes(name) ? [name] : marked(name))),
  ];
  return ways.find((way) => way.length > 0) ?? [];
}

/** Of several fields that one mistake may be about, those that hold what is wrong. */
function holding(places: readonly string[], { value }: Found, now: Typed): readonly string[] {
  const same = places.filter(
    (name) => value !== undefined && now.text(name) === String(value).trim(),
  );
  return places.length > 1 && same.length > 0 ? same : places;
}

const inputsIn = (form: HTMLFormElement): HTMLInputElement[] =>
  fieldsIn(form).filter((one) => one instanceof HTMLInputElement);

/** Fields that have to be filled in, and are empty. Which file was picked, its form knows. */
const emptyIn = (form: HTMLFormElement): [string, Mistake][] =>
  inputsIn(form)
    .filter((one) => one.required && one.type !== 'file' && one.validity.valueMissing)
    .map((one) => [one.name, { code: 'missing' }]);

const KINDS: Readonly<Record<string, string>> = {
  date: 'day',
  time: 'time',
  number: 'whole',
};

/**
 * Fields in which the browser could not read what is there, such as a day without its year. It gives
 * them as empty, and what was meant would be lost without a word.
 */
const unreadIn = (form: HTMLFormElement): [string, Mistake][] =>
  inputsIn(form)
    .filter((one) => one.validity.badInput)
    .map((one) => [one.name, { code: 'wrong_form', kind: KINDS[one.type] }]);

/**
 * A number that is sent in another unit than it is typed in, such as hours that are sent as minutes.
 * The server's limit would only mislead there.
 */
function kindAs(
  { kind, value, most = Infinity }: Found,
  text: string,
  hasUnit: boolean,
): string | undefined {
  // A 0 stands for what is no number, or is one in any unit.
  const isOther = typeof value === 'number' && (value === 0 ? hasUnit : value !== Number(text));
  return isOther ? (value > most ? 'too_much' : 'too_little') : kind;
}

/** What is wrong with a field by what was typed there. An empty one is missing, not odd. */
function asTyped(one: Found, text: string, hasUnit: boolean): Mistake | null {
  const { code, isZero, least, most, text: own } = one;
  if (isZero === true && !/[1-9]|^\D+$/.test(text)) {
    return null;
  }
  return text === '' && code === 'wrong_form' && own === undefined
    ? { code: 'missing' }
    : { code, kind: kindAs(one, text, hasUnit), least, most, text: own };
}

/** What was typed. Of several fields with one name, the one at the same place in its list. */
function textAt({ exact }: Found, all: readonly string[]): string {
  const place = exact.split('.').findLast((part) => /^\d+$/.test(part)) ?? '0';
  return (all[all.length > 1 ? Number(place) : 0] ?? '').trim();
}

interface Asked {
  readonly check: Check;
  readonly marks: Marks;
  /** The fields that can show what is wrong with them. */
  readonly names: readonly string[];
}

/** Every mistake in a form, by the name of its field. The first one of each counts. */
function mistakesIn(form: HTMLFormElement, { check, marks, names }: Asked): Mistakes {
  const now = typed(new FormData(form));
  const found = new Map(unreadIn(form));
  for (const one of check(now)) {
    const places = placesOf(one, names, marks);
    // What the form itself refuses is never sent, even where no field shows it.
    const own = one.isOwn === true && places.length === 0 ? [one.field] : places;
    for (const name of holding(own, one, now)) {
      // The unit is picked in a field of its own beside it.
      const hasUnit = now.text(`${name}.unit`) !== '';
      const mistake = asTyped(one, textAt(one, now.all(name)), hasUnit);
      if (mistake !== null && !found.has(name)) {
        found.set(name, mistake);
      }
    }
  }
  for (const [name, mistake] of emptyIn(form)) {
    if (!found.has(name)) {
      found.set(name, mistake);
    }
  }
  return found;
}

const isSame = (one: Mistakes, other: Mistakes): boolean =>
  one.size === other.size &&
  [...one].every(([name, { code, kind, text }]) => {
    const same = other.get(name);
    return same?.code === code && same.kind === kind && same.text === text;
  });

/** Calls back once no finger or button is down, so that nothing moves away under it. */
function useOnceUp(): (then: () => void) => void {
  const isDown = useRef(false);
  const waiting = useRef<(() => void)[]>([]);
  useEffect(() => {
    const down = () => {
      isDown.current = true;
    };
    const up = () => {
      isDown.current = false;
      for (const then of waiting.current.splice(0)) {
        setTimeout(then, 0);
      }
    };
    addEventListener('pointerdown', down, true);
    addEventListener('pointerup', up, true);
    addEventListener('pointercancel', up, true);
    return () => {
      removeEventListener('pointerdown', down, true);
      removeEventListener('pointerup', up, true);
      removeEventListener('pointercancel', up, true);
    };
  }, []);
  return useCallback((then) => {
    if (isDown.current) {
      waiting.current.push(then);
    } else {
      setTimeout(then, 0);
    }
  }, []);
}

/** The name of the field that something happened in. */
export const nameOf = (one: EventTarget | null): string | null =>
  one instanceof Element ? one.getAttribute('name') : null;

/** Tells when someone leaves a field. From one dot to the next is still the same question. */
function useLeaving(place: RefObject<HTMLFormElement | null>, onLeave: (name: string) => void) {
  const leave = useEffectEvent(onLeave);
  useEffect(() => {
    const form = place.current;
    const left = (event: FocusEvent) => {
      const name = nameOf(event.target);
      if (name !== null && name !== nameOf(event.relatedTarget)) {
        leave(name);
      }
    };
    form?.addEventListener('focusout', left);
    return () => {
      form?.removeEventListener('focusout', left);
    };
  }, [place]);
}

export interface Live {
  /** What is said now. */
  readonly shown: Mistakes;
  /** The one that was found last, to be read aloud. Not those of a try to send: focus goes there. */
  readonly latest: string | null;
  readonly onType: (name: string) => void;
  readonly onLeave: (name: string) => void;
  /**
   * Shows everything that is wrong, or only what is in the fields that are asked for now. Answers
   * whether nothing is.
   */
  readonly onTry: (isAsked?: (name: string) => boolean) => boolean;
}

/**
 * Says what is wrong as soon as it is certain. Something too long is, with every letter more.
 * Anything else may still become right while someone types, so it waits until they leave the field.
 * What is said goes with the letter that mends it. A field that nobody touched is left alone until
 * the form is sent.
 */
export function useLive(place: RefObject<HTMLFormElement | null>, asked: Asked): Live {
  const [{ shown, latest }, setState] = useState<Pick<Live, 'shown' | 'latest'>>({
    shown: NONE,
    latest: null,
  });
  const typedIn = useRef(new Set<string>());
  const onceUp = useOnceUp();
  // Read when it is looked at, because what was picked may have changed what is asked for.
  const now = useRef(asked);
  useEffect(() => {
    now.current = asked;
  });

  const say = (isSaid: (name: string, mistake: Mistake) => boolean, news: string | null) => {
    if (place.current === null) {
      return;
    }
    const all = mistakesIn(place.current, now.current);
    setState((before) => {
      const shown = new Map(
        [...all].filter(([name, one]) => before.shown.has(name) || isSaid(name, one)),
      );
      const isNews = news !== null && shown.has(news) && !before.shown.has(news);
      const kept = before.latest !== null && shown.has(before.latest) ? before.latest : null;
      const latest = isNews ? news : kept;
      return isSame(before.shown, shown) && latest === before.latest ? before : { shown, latest };
    });
  };
  const onLeave = (name: string) => {
    onceUp(() => {
      const form = place.current;
      // The browser may not tell that someone typed, as long as it is no whole day.
      const isUnread = form !== null && unreadIn(form).some(([one]) => one === name);
      const isTyped = typedIn.current.has(name) || isUnread;
      say((one) => isTyped && one === name, name);
    });
  };
  useLeaving(place, onLeave);
  return {
    shown,
    latest,
    onLeave,
    onType: (name) => {
      typedIn.current.add(name);
      say((one, { code }) => code === 'too_long' && typedIn.current.has(one), name);
    },
    onTry: (isAsked = () => true) => {
      const found = place.current === null ? NONE : mistakesIn(place.current, now.current);
      const all = new Map([...found].filter(([name]) => isAsked(name)));
      setState({ shown: all, latest: null });
      return all.size === 0;
    },
  };
}
