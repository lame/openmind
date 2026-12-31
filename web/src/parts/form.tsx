import {
  type ComponentProps,
  createContext,
  type ReactNode,
  type RefObject,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import type { Failure, Schemas } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import type { Acting } from '../api/hooks.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import {
  Choices,
  FormBody,
  Input,
  More,
  Select,
  TextArea,
  toWrong,
  FileInput,
} from '../ui/field.tsx';
import { Alert, Button, Row } from '../ui/page.tsx';

/** What the server found wrong, by the name of the field. */
const Wrong = createContext<ReadonlyMap<string, string>>(new Map());
/** The names of the fields that may not stay empty. */
const Needed = createContext<readonly string[]>([]);

export function Failed({ failure }: { failure: Failure | undefined }) {
  const language = useLanguage();
  return failure === undefined ? null : <Alert>{explain(failure, language)}</Alert>;
}

/** The same as the server would say it. */
export const wrongIn = (fields: readonly Schemas['FieldProblem'][]): Failure => ({
  type: 'problem',
  problem: { code: 'wrong_fields', status: 422, reference: '', fields },
});

/**
 * Fields in which the browser could not read what is there, such as a day without its year. It gives
 * them as empty, and what was meant would be lost without a word.
 */
const unreadIn = (form: HTMLFormElement): string[] =>
  [...form.elements]
    .filter((one) => one instanceof HTMLInputElement && one.validity.badInput)
    .map((one) => one.getAttribute('name') ?? '');

type Marks = Readonly<Record<string, readonly string[]>>;

function useWrong(failure: Failure | undefined, marks: Marks): ReadonlyMap<string, string> {
  const messages = useMessages();
  const fields = failure?.type === 'problem' ? (failure.problem.fields ?? []) : [];
  return new Map(
    fields.flatMap(({ field, code }) =>
      (marks[field] ?? [field]).map((name) => [name, messages.wrongFields[code]] as const),
    ),
  );
}

/**
 * The names of the fields that may not stay empty. They follow from what the form shows, so it is read
 * again when someone types, and when fields come or go.
 */
function useNeeded(
  needs: ((typed: Typed) => readonly string[]) | undefined,
): [RefObject<HTMLFormElement | null>, readonly string[]] {
  const place = useRef<HTMLFormElement>(null);
  const watch = useCallback((again: () => void) => {
    const form = place.current;
    if (form === null) {
      return () => undefined;
    }
    const watcher = new MutationObserver(again);
    watcher.observe(form, { childList: true, subtree: true });
    form.addEventListener('input', again);
    return () => {
      watcher.disconnect();
      form.removeEventListener('input', again);
    };
  }, []);
  const names = useSyncExternalStore(watch, () =>
    place.current === null ? '' : (needs?.(typed(new FormData(place.current))) ?? []).join('\n'),
  );
  return [place, names.split('\n')];
}

/** A form that sends one action. Its fields have the names that the server uses. */
export function Form({
  acting,
  submit,
  marks = {},
  needs,
  onSend,
  onTyped,
  more,
  children,
}: {
  acting: Pick<Acting<ActPath>, 'busy' | 'failure'>;
  submit: string;
  /** The fields that stand for one of the server's, where the names differ. */
  marks?: Marks | undefined;
  /** The names of the fields that may not stay empty, with what is typed now. They get a mark. */
  needs?: ((typed: Typed) => readonly string[]) | undefined;
  onSend: (typed: Typed) => void;
  /** Someone began to change it. */
  onTyped?: (() => void) | undefined;
  /** Other things to do, next to the main button. */
  more?: ReactNode;
  children: ReactNode;
}) {
  const [unread, setUnread] = useState<readonly string[]>([]);
  const failure =
    unread.length > 0
      ? wrongIn(unread.map((field) => ({ field, code: 'wrong_form' })))
      : acting.failure;
  const all = useWrong(failure, marks);
  // What was changed since. Whether it is right now, the next try tells.
  const [changed, setChanged] = useState<readonly string[]>([]);
  const wrong = new Map([...all].filter(([name]) => !changed.includes(name)));
  const isMended = all.size > 0 && wrong.size === 0;
  const [place, needed] = useNeeded(needs);
  // Where the person was when they sent it, until they type on.
  const sentFrom = useRef<Element | null>(null);
  useEffect(() => {
    const from = sentFrom.current;
    if (from === null || acting.busy || failure === undefined || place.current === null) {
      return;
    }
    sentFrom.current = null;
    const at = document.activeElement;
    // An answer can take a while, and whoever went on meanwhile must not be moved.
    if (at === from || at === document.body) {
      toWrong(place.current);
    }
  });
  return (
    <form
      ref={place}
      noValidate
      onInput={(event) => {
        onTyped?.();
        sentFrom.current = null;
        const name = event.target instanceof Element ? event.target.getAttribute('name') : null;
        if (name !== null && wrong.has(name)) {
          setChanged([...changed, name]);
        }
      }}
      onSubmit={(event) => {
        event.preventDefault();
        sentFrom.current = document.activeElement;
        setChanged([]);
        const found = unreadIn(event.currentTarget);
        setUnread(found);
        if (found.length === 0) {
          onSend(typed(new FormData(event.currentTarget)));
        }
      }}
    >
      <Wrong value={wrong}>
        <Needed value={needed}>
          <FormBody>{children}</FormBody>
        </Needed>
      </Wrong>
      <Failed failure={isMended ? undefined : failure} />
      <Row>
        <Button busy={acting.busy}>{submit}</Button>
        {more}
      </Row>
    </form>
  );
}

export const useWrongIn = (name: string): string | undefined => useContext(Wrong).get(name);

/** What the form knows about one of its fields. */
function useStanding({ name, required = false }: { name: string; required?: boolean | undefined }) {
  const needed = useContext(Needed);
  return { wrong: useWrongIn(name), required: required || needed.includes(name) };
}

/** Fields under a title that opens them, and one that is wrong opens it too. */
export function MoreFields({
  fields,
  ...facts
}: Omit<ComponentProps<typeof More>, 'wrong'> & { fields: readonly string[] }) {
  const wrong = useContext(Wrong);
  return <More {...facts} wrong={fields.some((field) => wrong.has(field)) ? wrong : undefined} />;
}

export const TextField = (facts: ComponentProps<typeof Input>) => (
  <Input {...facts} {...useStanding(facts)} />
);
export const FileField = (facts: ComponentProps<typeof FileInput>) => (
  <FileInput {...facts} {...useStanding(facts)} />
);
export const LongTextField = (facts: ComponentProps<typeof TextArea>) => (
  <TextArea {...facts} {...useStanding(facts)} />
);
export const SelectField = (facts: ComponentProps<typeof Select>) => (
  <Select {...facts} {...useStanding(facts)} />
);
export const ChoicesField = (facts: ComponentProps<typeof Choices>) => (
  <Choices {...facts} {...useStanding(facts)} />
);
