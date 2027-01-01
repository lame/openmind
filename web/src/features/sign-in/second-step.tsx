import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Note } from '../../ui/page.tsx';

type Way = 'authenticator' | 'recovery_code';

/** The second factor, by any of the ways this person has. */
export function SecondStep({
  step,
  onDone,
  more,
}: {
  step: Schemas['SecondStep'];
  onDone: () => void;
  more?: ReactNode;
}) {
  const texts = useMessages().signInPage;
  const { passkeys } = usePlatform();
  const finishing = useAct('/api/v1/auth/second-step/finish');
  const [wasClosed, setWasClosed] = useState(false);
  const { challenge_id, passkey: ask } = step;

  const finish = async (proof: Schemas['SecondProof']) => {
    const outcome = await finishing.act({ challenge_id, proof, client: 'web' });
    if (outcome.type === 'ok') {
      onDone();
    }
  };
  const withPasskey = async (wanted: Schemas['PasskeyAsk']) => {
    const passkey = await passkeys.use(wanted);
    setWasClosed(passkey === null);
    if (passkey !== null) {
      await finish({ type: 'passkey', ...passkey });
    }
  };
  const canType = step.ways.some((way) => way !== 'passkey');
  return (
    <>
      <Note>{texts.secondStep}</Note>
      {ask != null && passkeys.works && (
        <Button busy={finishing.busy} onPress={() => void withPasskey(ask)}>
          {texts.withPasskey}
        </Button>
      )}
      {wasClosed && <Alert>{texts.noPasskey}</Alert>}
      {canType ? (
        <TypedStep ways={step.ways} acting={finishing} more={more} onSend={finish} />
      ) : (
        <>
          <Failed failure={finishing.failure} />
          {more}
        </>
      )}
    </>
  );
}

function TypedStep({
  ways,
  acting,
  more,
  onSend,
}: {
  ways: readonly Schemas['SecondWay'][];
  acting: Parameters<typeof Form>[0]['acting'];
  more: ReactNode;
  onSend: (proof: Schemas['SecondProof']) => Promise<void>;
}) {
  const texts = useMessages().signInPage;
  const [way, setWay] = useState<Way>(
    ways.includes('authenticator') ? 'authenticator' : 'recovery_code',
  );
  const check = useRules('/api/v1/auth/second-step/finish', (typed) => ({
    proof: { type: way, code: typed.text('code') },
  }));
  const other: Way = way === 'authenticator' ? 'recovery_code' : 'authenticator';
  return (
    <Form
      acting={acting}
      submit={texts.goOn}
      check={check}
      onSend={(typed) => void onSend({ type: way, code: typed.text('code') })}
      more={
        <>
          {ways.includes(other) && (
            <Button
              quiet
              onPress={() => {
                setWay(other);
              }}
            >
              {other === 'authenticator' ? texts.useAuthenticator : texts.useRecovery}
            </Button>
          )}
          {more}
        </>
      }
    >
      <TextField
        key={way}
        name="code"
        required
        label={way === 'authenticator' ? texts.authenticatorCode : texts.recoveryCode}
        autoComplete={way === 'authenticator' ? 'one-time-code' : 'off'}
        inputMode={way === 'authenticator' ? 'numeric' : 'text'}
      />
    </Form>
  );
}
