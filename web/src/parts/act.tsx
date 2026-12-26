import { type ReactNode, useState } from 'react';
import type { ActAnswer, ActInput, ActPath } from '../api/client.ts';
import { useAct } from '../api/hooks.ts';
import type { Typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import { Button, Dialog } from '../ui/page.tsx';
import { Failed, Form } from './form.tsx';

/** A form that is one action, and nothing more. */
export function ActForm<Path extends ActPath>({
  path,
  version = 0,
  read,
  submit,
  onDone,
  onTyped,
  more,
  children,
}: {
  path: Path;
  /**
   * Of what the form changes. It stays the one of when the form opened, also when a colleague changes
   * the same thing meanwhile. So the server refuses, and nobody undoes what they did not see.
   */
  version?: number;
  read: (typed: Typed, version: number) => ActInput<Path>;
  submit?: string;
  onDone?: (answer: ActAnswer<Path>) => void;
  onTyped?: () => void;
  more?: ReactNode;
  children: ReactNode;
}) {
  const messages = useMessages();
  const [opened] = useState(version);
  const acting = useAct(path);
  const send = async (input: ActInput<Path>) => {
    const outcome = await acting.act(input);
    if (outcome.type === 'ok') {
      onDone?.(outcome.value);
    }
  };
  return (
    <Form
      acting={acting}
      submit={submit ?? messages.save}
      onSend={(typed) => void send(read(typed, opened))}
      onTyped={onTyped}
      more={more}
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
  onDone?: () => void;
  children: ReactNode;
}) {
  const acting = useAct(path);
  const send = async () => {
    const outcome = await acting.act(input);
    if (outcome.type === 'ok') {
      onDone?.();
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

/** A button that opens a form over the page. */
export function OpenForm({
  label,
  said,
  title = label,
  isShow = false,
  children,
}: {
  label: string;
  said?: string;
  title?: string;
  /** It shows something, so there is nothing to cancel, only to close. */
  isShow?: boolean;
  /** Gets how to close it, and a button that does. */
  children: (close: () => void, cancel: ReactNode) => ReactNode;
}) {
  const messages = useMessages();
  const [isOpen, setIsOpen] = useState(false);
  const close = () => {
    setIsOpen(false);
  };
  const cancel = (
    <Button quiet onPress={close}>
      {isShow ? messages.close : messages.cancel}
    </Button>
  );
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
      {isOpen && (
        <Dialog title={title} onClose={close}>
          {children(close, cancel)}
        </Dialog>
      )}
    </>
  );
}
