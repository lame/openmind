import { useState } from 'react';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Form } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Alert, Note, Section } from '../../ui/page.tsx';

/** Whether the person wants news and offers by email. */
export function News() {
  const messages = useMessages();
  const texts = messages.emailsPage;
  const acting = useAct('/api/v1/me/consents/set');
  const [isSaved, setIsSaved] = useState(false);
  const save = async (marketing_email: boolean) => {
    const outcome = await acting.act({ marketing_email });
    setIsSaved(outcome.type === 'ok');
  };
  return (
    <Section title={texts.mine}>
      <Shown reading={useRead('/api/v1/me/consents')}>
        {({ marketing_email, comes_back_since, no_we_miss_you }) => (
          <>
            {comes_back_since != null && <Alert>{texts.comesBack}</Alert>}
            <Form
              acting={acting}
              submit={messages.save}
              onSend={(typed) => void save(typed.isOn('marketing_email'))}
              onTyped={() => {
                setIsSaved(false);
              }}
            >
              <Tick
                name="marketing_email"
                label={texts.wantIt}
                on={marketing_email === 'granted'}
              />
              <Note>{texts.ownStay}</Note>
            </Form>
            {no_we_miss_you === true && <Paused />}
          </>
        )}
      </Shown>
      <p role="status">{isSaved && messages.saved}</p>
    </Section>
  );
}

/** Someone who once asked for it can also take it back. */
function Paused() {
  const texts = useMessages().autoEmailsPage;
  return (
    <>
      <p>{texts.isPaused}</p>
      <ActButton path="/api/v1/me/we-miss-you/set" input={{ is_wanted: true }}>
        {texts.unpause}
      </ActButton>
    </>
  );
}
