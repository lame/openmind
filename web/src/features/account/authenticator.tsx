import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import type { Me } from '../../parts/me.ts';
import { useRules } from '../../parts/use-rules.ts';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { QrCode } from '../../ui/qr-code.tsx';

type OnCodes = (codes: readonly string[]) => void;

export function Authenticator({ me, onCodes }: { me: Me; onCodes: OnCodes }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const starting = useAct('/api/v1/auth/authenticator/start');
  const removing = useAct('/api/v1/auth/authenticator/remove');
  const [started, setStarted] = useState<Schemas['AuthenticatorStarted'] | null>(null);
  const start = async () => {
    const outcome = await starting.act({});
    if (outcome.type === 'ok') {
      setStarted(outcome.value);
    }
  };
  const isOn = me.second_ways.includes('authenticator');
  return (
    <Section title={texts.authenticator}>
      <Note>{texts.authenticatorWhy}</Note>
      {isOn && (
        <Row>
          <span>{texts.isOn}</span>
          <Button quiet busy={removing.busy} onPress={() => void removing.act({})}>
            {messages.remove}
          </Button>
        </Row>
      )}
      {!isOn && started === null && (
        <Button quiet busy={starting.busy} onPress={() => void start()}>
          {texts.addAuthenticator}
        </Button>
      )}
      {!isOn && started !== null && (
        <Confirming
          started={started}
          onDone={(codes) => {
            setStarted(null);
            onCodes(codes);
          }}
        />
      )}
      <Failed failure={starting.failure ?? removing.failure} />
    </Section>
  );
}

function Confirming({
  started,
  onDone,
}: {
  started: Schemas['AuthenticatorStarted'];
  onDone: OnCodes;
}) {
  const texts = useMessages().accountPage;
  const confirming = useAct('/api/v1/auth/authenticator/confirm');
  const confirm = async (code: string) => {
    const outcome = await confirming.act({ code });
    if (outcome.type === 'ok') {
      onDone(outcome.value.codes);
    }
  };
  return (
    <>
      <p>{texts.scan}</p>
      <QrCode text={started.address} label={texts.qr} />
      <p>
        {texts.orType} <code>{started.secret}</code>
      </p>
      <Form
        acting={confirming}
        submit={texts.turnOn}
        check={useRules('/api/v1/auth/authenticator/confirm', (typed) => ({
          code: typed.text('code'),
        }))}
        onSend={(typed) => void confirm(typed.text('code'))}
      >
        <TextField
          name="code"
          required
          label={texts.appCode}
          inputMode="numeric"
          autoComplete="one-time-code"
        />
      </Form>
    </>
  );
}

/** Shown once, right after they were made. */
export function Recovery({
  me,
  codes,
  onCodes,
}: {
  me: Me;
  codes: readonly string[];
  onCodes: OnCodes;
}) {
  const texts = useMessages().accountPage;
  const renewing = useAct('/api/v1/auth/recovery-codes/renew');
  const renew = async () => {
    const outcome = await renewing.act({});
    if (outcome.type === 'ok') {
      onCodes(outcome.value.codes);
    }
  };
  if (me.second_ways.length === 0) {
    return null;
  }
  return (
    <Section title={texts.recovery}>
      {codes.length > 0 && (
        <div role="status">
          <Note>{texts.recoveryWhy}</Note>
          <List>
            {codes.map((code) => (
              <Item key={code}>
                <code>{code}</code>
              </Item>
            ))}
          </List>
        </div>
      )}
      <Button quiet busy={renewing.busy} onPress={() => void renew()}>
        {texts.newRecovery}
      </Button>
      <Failed failure={renewing.failure} />
    </Section>
  );
}
