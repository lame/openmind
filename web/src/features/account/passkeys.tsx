import { useEffect, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, OpenForm } from '../../parts/act.tsx';
import { Form, TextField } from '../../parts/form.tsx';
import type { Me } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Item, List, Note, Row, Section } from '../../ui/page.tsx';

export function Passkeys({ me, onCodes }: { me: Me; onCodes: (codes: readonly string[]) => void }) {
  const texts = useMessages().accountPage;
  const { passkeys } = usePlatform();
  const reading = useRead('/api/v1/auth/passkeys');
  const { outcome, isOld } = reading;
  const kept = outcome?.type === 'ok' && !isOld ? outcome.value : undefined;
  // A new one is on the device before the server has it. Told the list then, the device would drop it.
  const [isAdding, setIsAdding] = useState(false);
  useEffect(() => {
    if (kept !== undefined && !isAdding) {
      const ids = kept.items.map(({ credential_id }) => credential_id);
      void passkeys.tellKept(kept.site, me.person_id, ids);
    }
  }, [isAdding, kept, me.person_id, passkeys]);
  return (
    <Section title={texts.passkeys}>
      <Note>{texts.passkeysWhy}</Note>
      <Shown reading={reading}>
        {({ items }) => (
          <List>
            {items.map((passkey) => (
              <OnePasskey key={passkey.credential_id} passkey={passkey} />
            ))}
          </List>
        )}
      </Shown>
      {passkeys.works && <AddPasskey onCodes={onCodes} onAdding={setIsAdding} />}
    </Section>
  );
}

function OnePasskey({ passkey }: { passkey: Schemas['PasskeyInfo'] }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const language = useLanguage();
  const { credential_id, label, created_at } = passkey;
  return (
    <Item
      actions={
        <OpenForm
          label={messages.remove}
          said={`${messages.remove}: ${label}`}
          title={texts.removePasskey(label)}
        >
          {(close, cancel) => (
            <>
              <p>{texts.removePasskeyWhy}</p>
              <Row>
                <ActButton
                  path="/api/v1/auth/passkeys/remove"
                  input={{ credential_id }}
                  onDone={close}
                >
                  {messages.remove}
                </ActButton>
                {cancel}
              </Row>
            </>
          )}
        </OpenForm>
      }
    >
      {label}
      <Note>{texts.added(momentText(created_at, language))}</Note>
    </Item>
  );
}

export function AddPasskey({
  onCodes,
  onAdding,
}: {
  onCodes: (codes: readonly string[]) => void;
  onAdding?: (isAdding: boolean) => void;
}) {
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
    onAdding?.(true);
    const made = await passkeys.make(started.value);
    if (made === null) {
      onAdding?.(false);
      setWasClosed(true);
      return;
    }
    const { challenge_id } = started.value;
    const outcome = await finishing.act({ challenge_id, label, ...made });
    // After a failure nobody knows whether the server has it, until the page is opened anew.
    if (outcome.type === 'ok') {
      onAdding?.(false);
      setAdded((times) => times + 1);
      if (outcome.value.codes.length > 0) {
        onCodes(outcome.value.codes);
      }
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
        check={useRules('/api/v1/auth/passkeys/finish', (typed) => ({
          label: typed.text('label'),
        }))}
        onSend={(typed) => void add(typed.text('label'))}
      >
        <TextField name="label" required label={texts.passkeyName} hint={texts.passkeyNameHint} />
      </Form>
      {wasClosed && <Alert>{messages.signInPage.noPasskey}</Alert>}
    </>
  );
}
