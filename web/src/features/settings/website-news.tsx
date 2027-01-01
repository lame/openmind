import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Code, Item, List, Note, Section } from '../../ui/page.tsx';

type Server = Schemas['WebhookInfo'];

const KINDS = [
  'booking.changed',
  'class.changed',
  'order.paid',
  'order.refunded',
  'offer.changed',
  'person.erased',
] as const;
const MOST = 10;

/** Servers of the studio's own that are told what happens. */
export function WebsiteNews() {
  const texts = useMessages().websitesPage.news;
  const [secret, setSecret] = useState<string>();
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <p role="status">{secret === undefined ? '' : texts.once}</p>
      {secret !== undefined && (
        <>
          <Code>{secret}</Code>
          <CopyButton text={secret} label={texts.copy} />
        </>
      )}
      <Shown reading={useRead('/api/v1/webhooks')}>
        {({ items }) => (
          <>
            {items.length > 0 && (
              <List>
                {items.map((server) => (
                  <OneServer key={server.webhook_target_id} server={server} onSecret={setSecret} />
                ))}
              </List>
            )}
            {items.length < MOST && (
              <OpenForm label={texts.add}>
                {(close, cancel) => (
                  <ActForm
                    path="/api/v1/webhooks/add"
                    read={(typed) => ({
                      address: typed.text('address'),
                      kinds: KINDS.filter((kind) => typed.isOn(kind)),
                    })}
                    marks={{ kinds: [KINDS[0]] }}
                    submit={texts.add}
                    onDone={(made) => {
                      setSecret(made.secret);
                      close();
                    }}
                    more={cancel}
                  >
                    <TextField name="address" label={texts.address} hint={texts.addressHint} />
                    {KINDS.map((kind) => (
                      <Tick key={kind} name={kind} label={texts.kinds[kind]} on />
                    ))}
                  </ActForm>
                )}
              </OpenForm>
            )}
          </>
        )}
      </Shown>
    </Section>
  );
}

function OneServer({
  server: { webhook_target_id, address, kinds, ...went },
  onSecret,
}: {
  server: Server;
  onSecret: (secret: string) => void;
}) {
  const texts = useMessages().websitesPage.news;
  const input = { webhook_target_id };
  const time = new Intl.DateTimeFormat(useLanguage(), { dateStyle: 'medium', timeStyle: 'short' });
  const at = (when: string) => time.format(new Date(when));
  return (
    <Item
      actions={
        <>
          {went.paused && (
            <ActButton path="/api/v1/webhooks/resume" input={input} said={texts.resumeOf(address)}>
              {texts.resume}
            </ActButton>
          )}
          {typeof went.both_sign_until !== 'string' && (
            <OpenForm label={texts.replace} said={texts.replaceOf(address)}>
              {(close, cancel) => (
                <ActForm
                  path="/api/v1/webhooks/secret/replace"
                  read={() => input}
                  submit={texts.replace}
                  onDone={({ secret }) => {
                    onSecret(secret);
                    close();
                  }}
                  more={cancel}
                >
                  <p>{texts.replaces}</p>
                </ActForm>
              )}
            </OpenForm>
          )}
          <OpenForm label={texts.remove} said={texts.removeThis(address)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/webhooks/remove"
                read={() => input}
                submit={texts.remove}
                onDone={close}
                more={cancel}
              >
                <p>{texts.removes}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      <strong>{address}</strong>
      <Note>{kinds.map((kind) => texts.kinds[kind]).join(' · ')}</Note>
      <HowItWent went={went} at={at} />
      {typeof went.both_sign_until === 'string' && (
        <Note>{texts.bothUntil(at(went.both_sign_until))}</Note>
      )}
    </Item>
  );
}

function HowItWent({
  went: { paused, failing_since, last_heard_at },
  at,
}: {
  went: Pick<Server, 'paused' | 'failing_since' | 'last_heard_at'>;
  at: (when: string) => string;
}) {
  const texts = useMessages().websitesPage.news;
  if (paused) {
    return <Note>{texts.isPaused}</Note>;
  }
  if (typeof failing_since === 'string') {
    return <Note>{texts.isFailing(at(failing_since))}</Note>;
  }
  return (
    <Note>{typeof last_heard_at === 'string' ? texts.heard(at(last_heard_at)) : texts.notYet}</Note>
  );
}
