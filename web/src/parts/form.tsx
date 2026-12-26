import { type ComponentProps, createContext, type ReactNode, useContext, useState } from 'react';
import type { Failure, Schemas } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import type { Acting } from '../api/hooks.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { Choices, FormBody, Input, More, Select, TextArea } from '../ui/field.tsx';
import { Alert, Button, Row } from '../ui/page.tsx';

/** What the server found wrong, by the name of the field. */
const Wrong = createContext<ReadonlyMap<string, string>>(new Map());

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
  onSend,
  onTyped,
  more,
  children,
}: {
  acting: Pick<Acting<ActPath>, 'busy' | 'failure'>;
  submit: string;
  /** The fields that stand for one of the server's, where the names differ. */
  marks?: Marks | undefined;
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
  const wrong = useWrong(failure, marks);
  return (
    <form
      noValidate
      onInput={onTyped}
      onSubmit={(event) => {
        event.preventDefault();
        const found = unreadIn(event.currentTarget);
        setUnread(found);
        if (found.length === 0) {
          onSend(typed(new FormData(event.currentTarget)));
        }
      }}
    >
      <Wrong value={wrong}>
        <FormBody>{children}</FormBody>
      </Wrong>
      <Failed failure={failure} />
      <Row>
        <Button busy={acting.busy}>{submit}</Button>
        {more}
      </Row>
    </form>
  );
}

export const useWrongIn = (name: string): string | undefined => useContext(Wrong).get(name);

/** Fields under a title that opens them, and one that is wrong opens it too. */
export function MoreFields({
  fields,
  ...facts
}: Omit<ComponentProps<typeof More>, 'wrong'> & { fields: readonly string[] }) {
  const wrong = useContext(Wrong);
  return <More {...facts} wrong={fields.some((field) => wrong.has(field)) ? wrong : undefined} />;
}

export const TextField = (facts: ComponentProps<typeof Input>) => (
  <Input {...facts} wrong={useWrongIn(facts.name)} />
);
export const LongTextField = (facts: ComponentProps<typeof TextArea>) => (
  <TextArea {...facts} wrong={useWrongIn(facts.name)} />
);
export const SelectField = (facts: ComponentProps<typeof Select>) => (
  <Select {...facts} wrong={useWrongIn(facts.name)} />
);
export const ChoicesField = (facts: ComponentProps<typeof Choices>) => (
  <Choices {...facts} wrong={useWrongIn(facts.name)} />
);
