import { useQueryClient } from '@tanstack/react-query';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Outcome, Schemas } from '../api/client.ts';
import { useApi } from '../api/context.ts';
import { readEarly, useReadIf } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import { Input } from '../ui/field.tsx';
import { Item, List, Note, Stack } from '../ui/page.tsx';
import { NewClient } from './new-client.tsx';
import { usePassText } from './passes.ts';
import { Shown } from './shown.tsx';

export type AtDesk = Schemas['PersonAtDesk'];

const FIND = '/api/v1/desk/find';
/** One letter finds nobody, also on the server. */
const LEAST = 2;
/** Short enough to feel like at once, and long enough not to ask with every letter. */
const PAUSE = 150;

/** What was found last stays until the next is there, so that nothing jumps while one types. */
function useLast<T>(outcome: Outcome<T> | undefined): Outcome<T> | undefined {
  const [last, setLast] = useState(outcome);
  if (outcome !== undefined && outcome !== last) {
    setLast(outcome);
  }
  return outcome ?? last;
}

/** What is typed, once there was a short pause. */
function usePaused(typed: string): string {
  const [paused, setPaused] = useState(typed);
  useEffect(() => {
    const wait = setTimeout(() => {
      setPaused(typed);
    }, PAUSE);
    return () => {
      clearTimeout(wait);
    };
  }, [typed]);
  return paused;
}

export interface Finding {
  readonly studio: string;
  readonly label: string;
  /** What can be done with whoever is found. `clear` empties the line, for the next one. */
  readonly deeds: (found: AtDesk, clear: () => void) => ReactNode;
  /** What Enter does when only one person fits. Answers whether it did something. */
  readonly onOnly?: (found: AtDesk) => Promise<boolean>;
  /** Someone new was written down. */
  readonly onAdded: (person: string) => void;
  /** Goes to the line when it comes on the screen, where there is a keyboard. */
  readonly isFirst?: boolean;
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
  children,
}: Finding) {
  const api = useApi();
  const queries = useQueryClient();
  const place = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState('');
  const search = usePaused(typed).trim();
  const isOn = typed.trim().length >= LEAST;
  const line = () => place.current?.querySelector<HTMLInputElement>('input[type="search"]');
  useEffect(() => {
    if (isFirst && hasKeyboard()) {
      place.current?.querySelector('input')?.focus();
    }
  }, [isFirst]);
  const clear = () => {
    const field = line();
    if (field != null) {
      field.value = '';
      field.focus();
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
      clear();
    } else {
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
    <div ref={place} role="search">
      <Input
        name="find"
        type="search"
        label={label}
        autoComplete="off"
        onType={setTyped}
        onKey={onKey}
      />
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
                  clear();
                  onAdded(person);
                }}
              />
            }
          />
        </div>
      ) : (
        children
      )}
    </div>
  );
}

const hasKeyboard = (): boolean =>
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
  const { settingsPage } = useMessages();
  const reading = useReadIf(search.length >= LEAST, FIND, { studio_id: studio, search });
  const outcome = useLast(reading.outcome);
  return (
    <Stack>
      <Shown reading={{ ...reading, outcome }}>
        {({ items }) =>
          items.length === 0 ? (
            <div role="status">
              <Note>{settingsPage.nobody}</Note>
            </div>
          ) : (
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
    pass === undefined ? texts.noPasses : passText(pass),
    others.length > 0 && `+${others.length}`,
    missing_forms.length > 0 && texts.formMissing,
  ];
  return (
    <Item actions={children}>
      <strong>{fullName(person)}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
      <Note>{person.email ?? person.phone}</Note>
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
  const reading = useReadIf(true, FIND, { studio_id: studio, person_id: person });
  return (
    <Shown reading={reading}>
      {({ items: [found] }) => (found === undefined ? null : children(found))}
    </Shown>
  );
}
