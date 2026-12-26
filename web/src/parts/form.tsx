import { type ComponentProps, createContext, type ReactNode, useContext } from 'react';
import type { Failure } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import type { Acting } from '../api/hooks.ts';
import { type Typed, typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { explain } from '../i18n/explain.ts';
import { Choices, FormBody, Input, Select, TextArea } from '../ui/field.tsx';
import { Alert, Button, Row } from '../ui/page.tsx';

/** What the server found wrong, by the name of the field. */
const Wrong = createContext<ReadonlyMap<string, string>>(new Map());

export function Failed({ failure }: { failure: Failure | undefined }) {
  const language = useLanguage();
  return failure === undefined ? null : <Alert>{explain(failure, language)}</Alert>;
}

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
  const wrong = useWrong(acting.failure, marks);
  return (
    <form
      noValidate
      onInput={onTyped}
      onSubmit={(event) => {
        event.preventDefault();
        onSend(typed(new FormData(event.currentTarget)));
      }}
    >
      <Wrong value={wrong}>
        <FormBody>{children}</FormBody>
      </Wrong>
      <Failed failure={acting.failure} />
      <Row>
        <Button busy={acting.busy}>{submit}</Button>
        {more}
      </Row>
    </form>
  );
}

export const useWrongIn = (name: string): string | undefined => useContext(Wrong).get(name);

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
