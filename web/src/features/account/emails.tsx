import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { NotNow } from '../../parts/outages.tsx';
import { ActButton, ActForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { SERVICES } from '../../domain/names.ts';

/** The addresses of the person who is signed in, and a new one once its code came back. */
export function OwnEmails() {
  const texts = useMessages().accountPage;
  return (
    <Section title={texts.emails}>
      <Note>{texts.emailsWhy}</Note>
      <Shown reading={useRead('/api/v1/auth/emails')}>
        {({ items, services }) => (
          <>
            <List>
              {items.map((contact) => (
                <OneEmail
                  key={contact.contact_point_id}
                  contact={contact}
                  isOnly={!items.some((one) => one.signs_in && one !== contact)}
                />
              ))}
            </List>
            {services.length > 0 && <Services services={services} />}
          </>
        )}
      </Shown>
      <NewEmail />
    </Section>
  );
}

function Services({ services }: { services: readonly Schemas['Provider'][] }) {
  const texts = useMessages().accountPage;
  return (
    <>
      <p>{texts.services}</p>
      <Note>{texts.servicesWhy}</Note>
      <List>
        {services.map((provider) => (
          <Item
            key={provider}
            actions={
              <ActButton path="/api/v1/auth/services/remove" input={{ provider }}>
                {texts.removeService(SERVICES[provider])}
              </ActButton>
            }
          >
            {SERVICES[provider]}
          </Item>
        ))}
      </List>
    </>
  );
}

function OneEmail({ contact, isOnly }: { contact: Schemas['Contact']; isOnly: boolean }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const { address, contact_point_id, main, signs_in } = contact;
  const email = address.type === 'email' ? address.email : '';
  return (
    <Item
      actions={
        <>
          {!main && signs_in && (
            <ActButton
              path="/api/v1/auth/emails/make-main"
              input={{ contact_point_id }}
              said={texts.writeToThis(email)}
            >
              {texts.writeTo}
            </ActButton>
          )}
          {!isOnly && (
            <ActButton
              path="/api/v1/auth/emails/remove"
              input={{ contact_point_id }}
              said={texts.removeEmail(email)}
            >
              {messages.remove}
            </ActButton>
          )}
        </>
      }
    >
      {email}
      {main && <Note>{texts.mainEmail}</Note>}
      {!signs_in && <Note>{texts.notProven}</Note>}
    </Item>
  );
}

function NewEmail() {
  const { accountPage: texts, signInPage, outages } = useMessages();
  const language = useLanguage();
  const [email, setEmail] = useState('');
  const [sent, setSent] = useState<Schemas['CodeSent']>();
  const [isOpen, setIsOpen] = useState(false);
  const close = () => {
    setSent(undefined);
    setIsOpen(false);
  };
  const cancel = (
    <Button quiet onPress={close}>
      {signInPage.startOver}
    </Button>
  );
  if (!isOpen) {
    return (
      <Button
        quiet
        onPress={() => {
          setIsOpen(true);
        }}
      >
        {texts.addEmail}
      </Button>
    );
  }
  if (sent === undefined) {
    return (
      <ActForm
        key="address"
        path="/api/v1/auth/emails/start"
        read={(typed) => {
          setEmail(typed.text('email'));
          return { email: typed.text('email'), language };
        }}
        submit={signInPage.sendCode}
        onDone={setSent}
        more={cancel}
      >
        <TextField name="email" type="email" required label={texts.newEmail} autoComplete="email" />
      </ActForm>
    );
  }
  return (
    <>
      <p role="status">{signInPage.codeSent(email, sent.minutes)}</p>
      <NotNow what="emails" minutes={sent.minutes}>
        {outages.newCode(sent.minutes)}
      </NotNow>
      <ActForm
        key="code"
        path="/api/v1/auth/emails/finish"
        read={(typed) => ({ challenge_id: sent.challenge_id, code: typed.text('code') })}
        submit={texts.addEmail}
        onDone={close}
        more={cancel}
      >
        <TextField
          name="code"
          required
          label={signInPage.code}
          hint={signInPage.codeHint}
          inputMode="numeric"
          autoComplete="one-time-code"
        />
      </ActForm>
    </>
  );
}
