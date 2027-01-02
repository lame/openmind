import { type ReactNode, useState } from 'react';
import type { ActAnswer, ActInput, ActPath } from '../api/client.ts';
import { useAct } from '../api/hooks.ts';
import type { Typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import { Button, Dialog } from '../ui/page.tsx';
import type { Asked } from './asked.ts';
import { Failed, Form } from './form.tsx';
import type { Check } from './live-check.ts';
import type { Steps } from './steps.tsx';
import { found, useRules } from './use-rules.ts';

/** So many digits as every number of ours has, or fewer. */
const isWhole = (text: string): boolean => /^\d{1,9}$/.test(text);

/** What the form itself knows of, before it is held against what the server takes. */
const ownMistakes = (typed: Typed, needs: readonly string[], misfits: readonly string[]) => {
  const missing = needs.filter((field) => typed.text(field) === '');
  return [
    ...missing.map((field) => found(field, 'missing')),
    ...misfits
      .filter((field) => !missing.includes(field))
      .map((field) => found(field, 'wrong_form')),
  ];
};

/** A form that is one action, and nothing more. */
export function ActForm<Path extends ActPath>({
  path,
  version = 0,
  read,
  needs,
  wholes = [],
  misfits = () => [],
  check,
  isEither = false,
  marks,
  submit,
  onDone,
  onTyped,
  more,
  steps,
  children,
}: {
  path: Path;
  /**
   * Of what the form changes. It stays the one of when the form opened, also when a colleague changes
   * the same thing meanwhile. So the server refuses, and nobody undoes what they did not see.
   */
  version?: number;
  read: (typed: Typed, version: number) => ActInput<Path>;
  /** The names of the fields that may not stay empty. Without them, nothing is sent. */
  needs?: (typed: Typed) => readonly string[];
  /**
   * Fields that need a whole number, which may be 0. A number that is no such thing is read as 0, and
   * nobody would say so.
   */
  wholes?: readonly string[];
  /** The names of filled fields that hold what the server could not even read. */
  misfits?: (typed: Typed) => readonly string[];
  /** What else the form knows is wrong, in words of its own. */
  check?: Check | undefined;
  /** One of what it needs is enough, so none of them is marked as needed. */
  isEither?: boolean;
  /** Where to show what the server says about a field that is asked for under other names. */
  marks?: Readonly<Record<string, readonly string[]>>;
  submit?: string;
  onDone?: (answer: ActAnswer<Path>) => void;
  onTyped?: () => void;
  more?: ReactNode;
  /** For a long one that is filled in step by step. Its fields stand in `Step`s. */
  steps?: Steps | undefined;
  children: ReactNode;
}) {
  const messages = useMessages();
  const [opened] = useState(version);
  const acting = useAct(path);
  const byRules = useRules(path, (typed) => read(typed, opened));
  const send = async (input: ActInput<Path>) => {
    const finishing = steps === undefined ? '' : await steps.finishing();
    const outcome = await acting.act(input, finishing);
    if (outcome.type === 'ok') {
      onDone?.(outcome.value);
    } else {
      steps?.onRefused(outcome);
    }
  };
  return (
    <Form
      acting={acting}
      submit={submit ?? messages.save}
      marks={marks}
      needs={(typed) => [...wholes, ...(isEither ? [] : (needs?.(typed) ?? []))]}
      check={(typed) => [
        ...ownMistakes(
          typed,
          needs?.(typed) ?? [],
          misfits(typed).concat(wholes.filter((name) => !isWhole(typed.text(name)))),
        ),
        ...(check?.(typed) ?? []),
        ...byRules(typed),
      ]}
      onSend={(typed) => {
        void send(read(typed, opened));
      }}
      onTyped={onTyped}
      more={more}
      steps={steps}
    >
      {children}
    </Form>
  );
}

/** A button that is one action. */
export function ActButton<Path extends ActPath>({
  path,
  input,
  said,
  onDone,
  children,
}: {
  path: Path;
  input: ActInput<Path>;
  said?: string;
  onDone?: (answer: ActAnswer<Path>) => void;
  children: ReactNode;
}) {
  const acting = useAct(path);
  const send = async () => {
    const outcome = await acting.act(input);
    if (outcome.type === 'ok') {
      onDone?.(outcome.value);
    }
  };
  return (
    <>
      <Button quiet busy={acting.busy} said={said} onPress={() => void send()}>
        {children}
      </Button>
      <Failed failure={acting.failure} />
    </>
  );
}

function Close({ isShow, onPress }: { isShow: boolean; onPress: () => void }) {
  const messages = useMessages();
  return (
    <Button quiet onPress={onPress}>
      {isShow ? messages.close : messages.cancel}
    </Button>
  );
}

/** A button that opens a form over the page. */
export function OpenForm({
  label,
  said,
  title = said ?? label,
  isShow = false,
  asked,
  isOpenAtFirst = false,
  isHeld = false,
  onClose,
  children,
}: {
  label: string;
  said?: string;
  title?: string;
  /** It shows something, so there is nothing to cancel, only to close. */
  isShow?: boolean;
  /** From `useAsked`, where a link may open it too. */
  asked?: Asked;
  isOpenAtFirst?: boolean;
  /** It can't be closed now, as with `Dialog`. */
  isHeld?: boolean;
  onClose?: () => void;
  /** Gets how to close it, and a button that does. */
  children: (close: () => void, cancel: ReactNode) => ReactNode;
}) {
  const [isOpen, setIsOpen] = useState(isOpenAtFirst);
  const close = () => {
    setIsOpen(false);
    asked?.onClosed();
    onClose?.();
  };
  const cancel = !isHeld && <Close isShow={isShow} onPress={close} />;
  return (
    <>
      <Button
        quiet
        said={said}
        onPress={() => {
          setIsOpen(true);
        }}
      >
        {label}
      </Button>
      {(isOpen || asked?.isAsked === true) && (
        <Dialog title={title} isHeld={isHeld} onClose={close}>
          {children(close, cancel)}
        </Dialog>
      )}
    </>
  );
}
