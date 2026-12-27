import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { GrantList, PowerFields, readPower } from '../../parts/grants.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';

type ApiScope = Schemas['ApiScope'];

/** What programs may do in this company, and those that were let in by hand. */
export function ProgramSettings() {
  const texts = useMessages().programsPage;
  return (
    <>
      <Shown reading={useRead('/api/v1/agents/grants')}>
        {({ items, scopes, address }) => (
          <>
            <Section title={texts.everyones}>
              <Note>{texts.connect(address)}</Note>
              <GrantList grants={items} everyone />
            </Section>
            <Section title={texts.keys}>
              <Note>{texts.keysWhy}</Note>
              <OpenForm label={texts.addKey}>
                {(close, cancel) => <KeyForm scopes={scopes} onDone={close} cancel={cancel} />}
              </OpenForm>
            </Section>
          </>
        )}
      </Shown>
      <Section title={texts.listed}>
        <Note>{texts.listedWhy}</Note>
        <Programs />
      </Section>
    </>
  );
}

function KeyForm({
  scopes,
  onDone,
  cancel,
}: {
  scopes: readonly ApiScope[];
  onDone: () => void;
  cancel: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.programsPage;
  const [key, setKey] = useState<string>();
  if (key !== undefined) {
    return (
      <>
        <p>{texts.copyNow}</p>
        <p>
          <code>{key}</code>
        </p>
        <Button onPress={onDone}>{messages.done}</Button>
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/agents/keys/create"
      submit={texts.addKey}
      read={(typed) => ({ name: typed.text('name'), ...readPower(typed, scopes) })}
      onDone={(made) => {
        setKey(made.key);
      }}
      more={cancel}
    >
      <TextField name="name" required label={texts.name} />
      <PowerFields scopes={scopes} chosen={[]} />
    </ActForm>
  );
}

function Programs() {
  const messages = useMessages();
  const texts = messages.programsPage;
  return (
    <>
      <Shown reading={useRead('/api/v1/agents/programs')}>
        {({ items }) => (
          <List>
            {items.map(({ client_id, name, redirect_uris }) => (
              <Item
                key={client_id}
                actions={
                  <ActButton path="/api/v1/agents/programs/remove" input={{ client_id }}>
                    {messages.remove}
                  </ActButton>
                }
              >
                {name}
                <Note>
                  {texts.clientId}: {client_id}
                </Note>
                <Note>{redirect_uris.join(', ')}</Note>
              </Item>
            ))}
          </List>
        )}
      </Shown>
      <OpenForm label={texts.addProgram}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/agents/programs/add"
            submit={texts.addProgram}
            read={(typed) => ({
              name: typed.text('name'),
              redirect_uris: [typed.text('redirect_uris')],
            })}
            onDone={close}
            more={cancel}
          >
            <TextField name="name" required label={texts.name} />
            <TextField name="redirect_uris" label={texts.returns} />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}
