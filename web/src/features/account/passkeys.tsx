import { useState } from 'react';
import { useAct, useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Item, List, Note, Section } from '../../ui/page.tsx';

export function Passkeys({ onCodes }: { onCodes: (codes: readonly string[]) => void }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const language = useLanguage();
  const { passkeys } = usePlatform();
  const removing = useAct('/api/v1/auth/passkeys/remove');
  return (
    <Section title={texts.passkeys}>
      <Note>{texts.passkeysWhy}</Note>
      <Shown reading={useRead('/api/v1/auth/passkeys')}>
        {({ items }) => (
          <List>
            {items.map(({ credential_id, label, created_at }) => (
              <Item
                key={credential_id}
                actions={
                  <Button
                    quiet
                    busy={removing.busy}
                    onPress={() => void removing.act({ credential_id })}
                  >
                    {messages.remove}
                  </Button>
                }
              >
                {label}
                <Note>{texts.added(momentText(created_at, language))}</Note>
              </Item>
            ))}
          </List>
        )}
      </Shown>
      <Failed failure={removing.failure} />
      {passkeys.works && <AddPasskey onCodes={onCodes} />}
    </Section>
  );
}

function AddPasskey({ onCodes }: { onCodes: (codes: readonly string[]) => void }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const { passkeys } = usePlatform();
  const starting = useAct('/api/v1/auth/passkeys/start');
  const finishing = useAct('/api/v1/auth/passkeys/finish');
  const [wasClosed, setWasClosed] = useState(false);
  const [added, setAdded] = useState(0);
  const add = async (label: string) => {
    setWasClosed(false);
    const started = await starting.act({});
    if (started.type !== 'ok') {
      return;
    }
    const made = await passkeys.make(started.value);
    if (made === null) {
      setWasClosed(true);
      return;
    }
    const { challenge_id } = started.value;
    const outcome = await finishing.act({ challenge_id, label, ...made });
    if (outcome.type === 'ok') {
      setAdded((times) => times + 1);
      onCodes(outcome.value.codes);
    }
  };
  const acting = {
    busy: starting.busy || finishing.busy,
    failure: starting.failure ?? finishing.failure,
  };
  return (
    <>
      <Form
        key={added}
        acting={acting}
        submit={texts.addPasskey}
        onSend={(typed) => void add(typed.text('label'))}
      >
        <TextField name="label" required label={texts.passkeyName} hint={texts.passkeyNameHint} />
      </Form>
      {wasClosed && <Alert>{messages.signInPage.noPasskey}</Alert>}
    </>
  );
}
