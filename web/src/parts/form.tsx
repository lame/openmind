import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { Failure, Schemas } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import type { Acting } from '../api/hooks.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { Choices, FormBody, Input, Select, TextArea, toWrong } from '../ui/field.tsx';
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
  const [now, setNow] = useState(() => typed(new FormData()));
  const place = useRef<HTMLFormElement>(null);
  const isSent = useRef(false);
  useEffect(() => {
    if (isSent.current && !acting.busy && failure !== undefined && place.current !== null) {
      isSent.current = false;
      toWrong(place.current);
    }
  });
  return (
    <form
      ref={place}
      noValidate
      onInput={(event) => {
        onTyped?.();
        if (needs !== undefined) {
          setNow(typed(new FormData(event.currentTarget)));
        }
        const name = event.target instanceof Element ? event.target.getAttribute('name') : null;
        if (name !== null && wrong.has(name)) {
          setChanged([...changed, name]);
        }
      }}
      onSubmit={(event) => {
        event.preventDefault();
        isSent.current = true;
        setChanged([]);
        const found = unreadIn(event.currentTarget);
        setUnread(found);
        if (found.length === 0) {
          onSend(typed(new FormData(event.currentTarget)));
        }
      }}
    >
      <Wrong value={wrong}>
        <Needed value={needs?.(now) ?? []}>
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

export const TextField = (facts: ComponentProps<typeof Input>) => (
  <Input {...facts} {...useStanding(facts)} />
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
