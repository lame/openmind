import { lazy, Suspense, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import { can, type Me } from '../../parts/me.ts';
import { GrantList } from '../../parts/grants.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { Button, Item, List, Note, Page, Section } from '../../ui/page.tsx';
import { Cards } from './cards.tsx';
import { OwnCredit, OwnGiftCards } from './credit.tsx';
import { Bills } from './bills.tsx';
import { Friends } from './friends.tsx';
import { Memberships, Passes } from './owned.tsx';
import { Authenticator, Recovery } from './authenticator.tsx';
import { OwnEmails } from './emails.tsx';
import { News } from './news.tsx';
import { OwnPhotos } from './photos.tsx';
import { OwnTexts } from './texts.tsx';
import { OwnData } from './own-data.tsx';
import { Passkeys } from './passkeys.tsx';

const DeskPin = lazy(async () => {
  const { DeskPin: Part } = await import('./desk-pin.tsx');
  return { default: Part };
});

export function AccountPage({ onSignedOut }: { onSignedOut: () => void }) {
  const texts = useMessages().accountPage;
  const [codes, setCodes] = useState<readonly string[]>([]);
  return (
    <Page title={texts.title}>
      <Shown reading={useRead('/api/v1/me')}>
        {(me) => (
          <>
            {me.level != null && <p>{texts.level(me.level.name)}</p>}
            <Bills />
            <Memberships me={me} />
            <Passes />
            <OwnCredit />
            <OwnGiftCards />
            <Friends />
            <Cards />
            <Name me={me} />
            <OwnPhotos />
            <OwnEmails />
            <News />
            <OwnTexts />
            <Password me={me} />
            <Passkeys me={me} onCodes={setCodes} />
            <Authenticator me={me} onCodes={setCodes} />
            {can(me, 'bookings.edit') && (
              <Suspense fallback={null}>
                <DeskPin me={me} />
              </Suspense>
            )}
            <Recovery me={me} codes={codes} onCodes={setCodes} />
            <Programs me={me} />
            <Sessions />
            <OwnData me={me} onSignedOut={onSignedOut} />
            <SignOut onSignedOut={onSignedOut} />
          </>
        )}
      </Shown>
    </Page>
  );
}

function Name({ me }: { me: Me }) {
  const messages = useMessages();
  const acting = useAct('/api/v1/me/update');
  const read = (typed: Typed) => ({
    given_name: typed.text('given_name'),
    family_name: typed.text('family_name'),
  });
  return (
    <Section title={messages.accountPage.name}>
      <Form
        acting={acting}
        submit={messages.save}
        check={useRules('/api/v1/me/update', read)}
        onSend={(typed) => void acting.act(read(typed))}
      >
        <TextField
          name="given_name"
          required
          label={messages.signInPage.givenName}
          value={me.given_name}
          autoComplete="given-name"
        />
        <TextField
          name="family_name"
          label={messages.signInPage.familyName}
          value={me.family_name}
          autoComplete="family-name"
        />
      </Form>
    </Section>
  );
}

function Password({ me }: { me: Me }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const acting = useAct('/api/v1/auth/password/set');
  const [saved, setSaved] = useState(0);
  const save = async (password: string) => {
    const outcome = await acting.act({ password });
    if (outcome.type === 'ok') {
      setSaved((times) => times + 1);
    }
  };
  return (
    <Section title={texts.password}>
      <p>{texts.passwordEnds}</p>
      <Form
        key={saved}
        acting={acting}
        submit={me.has_password ? texts.changePassword : texts.setPassword}
        check={useRules('/api/v1/auth/password/set', (typed) => ({
          password: typed.exact('password'),
        }))}
        onSend={(typed) => void save(typed.exact('password'))}
      >
        <TextField
          name="password"
          required
          type="password"
          label={texts.newPassword}
          hint={texts.passwordHint}
          autoComplete="new-password"
        />
      </Form>
      {saved > 0 && <p role="status">{messages.saved}</p>}
    </Section>
  );
}

/** The assistants and other programs that this person let in. */
function Programs({ me }: { me: Me }) {
  const texts = useMessages().programsPage;
  return (
    <Section title={texts.yours}>
      <Shown reading={useRead('/api/v1/agents/grants')}>
        {({ items, address }) => (
          <>
            <Note>{texts.connect(address)}</Note>
            <GrantList grants={items.filter((one) => one.person_id === me.person_id)} />
          </>
        )}
      </Shown>
    </Section>
  );
}

function Sessions() {
  const texts = useMessages().accountPage;
  const language = useLanguage();
  const reading = useRead('/api/v1/auth/sessions');
  const ending = useAct('/api/v1/auth/sessions/end');
  return (
    <Section title={texts.sessions}>
      <Shown reading={reading}>
        {({ items, sites }) => (
          <>
            <List>
              {items.map((one) => (
                <Item
                  key={one.session_id}
                  actions={
                    one.current ? undefined : (
                      <Button
                        quiet
                        busy={ending.busy}
                        onPress={() => void ending.act({ session_id: one.session_id })}
                      >
                        {texts.end}
                      </Button>
                    )
                  }
                >
                  {one.current ? texts.here : texts.clients[one.client]}
                  <Note>{texts.lastSeen(momentText(one.last_seen_at, language))}</Note>
                </Item>
              ))}
            </List>
            {sites.length > 0 && <Websites sites={sites} />}
            {items.length + sites.length > 1 && (
              <ActButton path="/api/v1/auth/sessions/end-others" input={{}}>
                {texts.endOthers}
              </ActButton>
            )}
          </>
        )}
      </Shown>
      <Failed failure={ending.failure} />
    </Section>
  );
}

function Websites({ sites }: { sites: Schemas['Sessions']['sites'] }) {
  const texts = useMessages().websitesPage;
  const language = useLanguage();
  const ending = useAct('/api/v1/auth/sessions/end-on-site');
  return (
    <>
      <h3>{texts.yours}</h3>
      <List>
        {sites.map(({ site_session_id, host, created_at }) => (
          <Item
            key={site_session_id}
            actions={
              <Button quiet busy={ending.busy} onPress={() => void ending.act({ site_session_id })}>
                {texts.end}
              </Button>
            }
          >
            {host}
            <Note>{texts.since(momentText(created_at, language))}</Note>
          </Item>
        ))}
      </List>
      <Failed failure={ending.failure} />
    </>
  );
}

function SignOut({ onSignedOut }: { onSignedOut: () => void }) {
  const texts = useMessages().accountPage;
  const leaving = useAct('/api/v1/auth/sign-out');
  const leave = async () => {
    const outcome = await leaving.act({});
    if (outcome.type === 'ok') {
      onSignedOut();
    }
  };
  return (
    <Section title={texts.signOut}>
      <Button quiet busy={leaving.busy} onPress={() => void leave()}>
        {texts.signOut}
      </Button>
      <Failed failure={leaving.failure} />
    </Section>
  );
}
