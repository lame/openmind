import { type ReactNode, useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { Button, Dialog, Item, List } from '../../ui/page.tsx';

/** Something that can be done with one row, in a form over the page. */
export interface RowForm<T> {
  readonly label: string;
  /** Gets the row as it was when the form was opened, so nobody overwrites what they did not see. */
  readonly show: (row: T, close: () => void, cancel: ReactNode) => ReactNode;
}

/** A list whose forms stay open with what was typed, also when a colleague removes the row. */
export function Rows<T>({
  rows,
  idOf,
  nameOf,
  empty,
  forms,
  children,
}: {
  rows: readonly T[];
  idOf: (row: T) => string;
  nameOf: (row: T) => string;
  /** Said when there are none. */
  empty: string;
  forms: (row: T) => readonly RowForm<T>[];
  children: (row: T) => ReactNode;
}) {
  const messages = useMessages();
  const [opened, setOpened] = useState<{ row: T; form: RowForm<T> }>();
  const close = () => {
    setOpened(undefined);
  };
  const cancel = (
    <Button quiet onPress={close}>
      {messages.cancel}
    </Button>
  );
  const buttons = (row: T) =>
    forms(row).map((form) => (
      <Button
        key={form.label}
        quiet
        said={`${form.label}: ${nameOf(row)}`}
        onPress={() => {
          setOpened({ row, form });
        }}
      >
        {form.label}
      </Button>
    ));
  return (
    <>
      {rows.length === 0 && <p>{empty}</p>}
      <List>
        {rows.map((row) => (
          <Item key={idOf(row)} actions={buttons(row)}>
            {children(row)}
          </Item>
        ))}
      </List>
      {opened !== undefined && (
        <Dialog title={nameOf(opened.row)} onClose={close}>
          {opened.form.show(opened.row, close, cancel)}
        </Dialog>
      )}
    </>
  );
}
