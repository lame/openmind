import { useQueryClient } from '@tanstack/react-query';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { Outcome, Schemas } from '../api/client.ts';
import { useApi } from '../api/context.ts';
import { readEarly, useReadIf } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import { Beside } from '../ui/beside.tsx';
import { Input } from '../ui/field.tsx';
import { Item, List, Note, Stack } from '../ui/page.tsx';
import { NewClient } from './new-client.tsx';
import { usePassText } from './passes.ts';
import { WithFace } from './face.tsx';
import { Shown } from './shown.tsx';

export type AtDesk = Schemas['PersonAtDesk'];

const FIND = '/api/v1/desk/find';
/** One letter finds nobody, also on the server. */
const LEAST = 2;
/** Short enough to feel like at once, and long enough not to ask with every letter. */
export const PAUSE = 150;

/** What was found last stays until the next is there, so that nothing jumps while one types. */
export function useLast<T>(outcome: Outcome<T> | undefined): Outcome<T> | undefined {
  const [last, setLast] = useState(outcome);
  if (outcome !== undefined && outcome !== last) {
    setLast(outcome);
  }
  return outcome ?? last;
}

/** What is typed, once there was a short pause, and a way to wait for no pause. */
function usePaused(typed: string): readonly [string, (now: string) => void] {
  const [paused, setPaused] = useState(typed);
  useEffect(() => {
    const wait = setTimeout(() => {
      setPaused(typed);
    }, PAUSE);
    return () => {
      clearTimeout(wait);
    };
  }, [typed]);
  return [paused, setPaused];
}

type Clear = (then: 'next' | 'opened') => void;

export interface Finding {
  readonly studio: string;
  readonly label: string;
  /** What can be done with whoever is found. `clear` empties the line: for the next one, or
   * to go on with what was opened. */
  readonly deeds: (found: AtDesk, clear: Clear) => ReactNode;
  /** What Enter does when only one person fits. Answers whether it did something. */
  readonly onOnly?: (found: AtDesk) => Promise<boolean>;
  /** Someone new was written down. */
  readonly onAdded: (person: string) => void;
  /** Goes to the line when it comes on the screen, where there is a keyboard. */
  readonly isFirst?: boolean;
  /** What stands before the line in the same row, where there is room. */
  readonly lead?: ReactNode;
  /** Shown while nobody is looked for. */
  readonly children?: ReactNode;
}

/**
 * Finds whoever stands at the desk while their name is typed, with what the desk needs to know of
 * them. Enter goes to the first of them, or does what there is to do when it is the only one.
 */
export function FindAtDesk({
  studio,
  label,
  deeds,
  onOnly,
  onAdded,
  isFirst = false,
  lead,
  children,
}: Finding) {
  const api = useApi();
  const queries = useQueryClient();
  const place = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState('');
  const [paused, settle] = usePaused(typed);
  const search = paused.trim();
  const isOn = typed.trim().length >= LEAST;
  const line = () => place.current?.querySelector<HTMLInputElement>('input[type="search"]');
  useEffect(() => {
    if (isFirst && hasKeyboard()) {
      place.current?.querySelector('input')?.focus();
    }
  }, [isFirst]);
  const clear: Clear = (then) => {
    const field = line();
    if (field != null) {
      field.value = '';
      // On a phone, the keyboard would come up over what was opened.
      if (then === 'next' && hasKeyboard()) {
        field.focus();
      }
    }
    setTyped('');
  };
  const toFirst = () => {
    place.current?.querySelector<HTMLElement>('[data-found] button')?.focus();
  };
  const enter = async (now: string) => {
    const input = { studio_id: studio, search: now };
    const outcome = await readEarly({ api, queries }, FIND, input);
    const items = outcome.type === 'ok' ? outcome.value.items : [];
    const [only, ...others] = items;
    // Someone may have gone on typing meanwhile.
    if (line()?.value.trim() !== now) {
      return;
    }
    if (only !== undefined && others.length === 0 && (await onOnly?.(only)) === true) {
      // Or the name of the next one is begun already.
      if (line()?.value.trim() === now) {
        clear('next');
      }
    } else {
      // What is on the screen may still be from before the last letters.
      flushSync(() => {
        settle(now);
      });
      toFirst();
    }
  };
  const onKey = (key: string) => {
    if (key === 'Enter' && isOn) {
      void enter(typed.trim());
    }
    if (key === 'Escape') {
      setTyped('');
    }
  };
  return (
    <>
      <div ref={place}>
        <Beside lead={lead}>
          <div role="search">
            <Input
              name="find"
              type="search"
              label={label}
              inLine={lead !== undefined}
              autoComplete="off"
              onType={setTyped}
              onKey={onKey}
            />
          </div>
        </Beside>
        {isOn ? (
          <div data-found>
            <Found
              studio={studio}
              search={search}
              deeds={(found) => deeds(found, clear)}
              more={
                <NewClient
                  typed={typed.trim()}
                  onAdded={(person) => {
                    onAdded(person);
                    clear('opened');
                  }}
                />
              }
            />
          </div>
        ) : null}
      </div>
      {!isOn && children}
    </>
  );
}

/** Where there is none, the one on the screen would come up over the page. */
export const hasKeyboard = (): boolean =>
  typeof window.matchMedia === 'function' && window.matchMedia('(pointer: fine)').matches;

function Found({
  studio,
  search,
  deeds,
  more,
}: {
  studio: string;
  search: string;
  deeds: (found: AtDesk) => ReactNode;
  more: ReactNode;
}) {
  const { deskPage, settingsPage } = useMessages();
  const reading = useReadIf(search.length >= LEAST, FIND, {
    studio_id: studio,
    search,
  });
  const outcome = useLast(reading.outcome);
  const count = outcome?.type === 'ok' ? outcome.value.items.length : undefined;
  return (
    <Stack>
      <div role="status">
        {count !== undefined && (
          <Note>{count === 0 ? settingsPage.nobody : deskPage.found(count)}</Note>
        )}
      </div>
      <Shown reading={{ ...reading, outcome }}>
        {({ items }) =>
          items.length > 0 && (
            <List>
              {items.map((found) => (
                <FoundLine key={found.person.person_id} found={found}>
                  {deeds(found)}
                </FoundLine>
              ))}
            </List>
          )
        }
      </Shown>
      {more}
    </Stack>
  );
}

/** One person, with what they can use now. */
export function FoundLine({ found, children }: { found: AtDesk; children: ReactNode }) {
  const messages = useMessages();
  const texts = messages.deskPage;
  const passText = usePassText();
  const { person, passes, missing_forms } = found;
  const [pass, ...others] = passes;
  const facts = [
    person.archived && messages.clientsPage.archived,
    pass === undefined ? messages.clientsPage.noPassNow : passText(pass),
    others.length > 0 && `+${others.length}`,
  ];
  return (
    <Item actions={children}>
      <WithFace name={person} photo={person.photo}>
        <strong>{fullName(person)}</strong>
        <Note>{facts.filter(Boolean).join(' · ')}</Note>
        {missing_forms.length > 0 && <Note urgent>{texts.formMissing}</Note>}
        <Note>{person.email ?? person.phone}</Note>
      </WithFace>
    </Item>
  );
}

/** Ends what the finder began for one person, such as one who was only just written down. */
export function FoundOne({
  studio,
  person,
  children,
}: {
  studio: string;
  person: string;
  children: (found: AtDesk) => ReactNode;
}) {
  const reading = useReadIf(true, FIND, {
    studio_id: studio,
    person_id: person,
  });
  return (
    <Shown reading={reading}>
      {({ items: [found] }) => (found === undefined ? null : children(found))}
    </Shown>
  );
}
