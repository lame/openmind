import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Note, Page } from '../../ui/page.tsx';

/** What the website put in the address. */
export type Asked = Schemas['GetSiteSignInAsked'];

/**
 * Signs a person in on a website of the studio, when that takes more than an emailed code. Nothing
 * happens by itself: a website could send somebody here without their asking.
 */
export function ForSitePage({
  asked,
  signIn,
  name,
}: {
  asked: Asked;
  signIn: ReactNode;
  /** For someone new. */
  name: ReactNode;
}) {
  const messages = useMessages();
  const me = useMe();
  if (me === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (me === null) {
    return (
      <Page title={messages.signInPage.title}>
        <p>{messages.websitesPage.signIn}</p>
        {signIn}
      </Page>
    );
  }
  if (me.given_name === '') {
    return <Page title={messages.signInPage.title}>{name}</Page>;
  }
  return <Asking asked={asked} me={me} />;
}

function Asking({ asked, me }: { asked: Asked; me: Me }) {
  const texts = useMessages().websitesPage;
  const reading = useRead('/api/v1/sites/session/asked', asked);
  const host = reading.outcome?.type === 'ok' ? reading.outcome.value.host : '…';
  return (
    <Page title={texts.asks(host)}>
      <Shown reading={reading}>
        {(website) => <Question asked={asked} website={website} me={me} />}
      </Shown>
    </Page>
  );
}

function Question({
  asked,
  website,
  me,
}: {
  asked: Asked;
  website: Schemas['SiteSignInAsked'];
  me: Me;
}) {
  const texts = useMessages().websitesPage;
  const { leave } = usePlatform();
  const [isDone, setIsDone] = useState(false);
  if (isDone) {
    return <p role="status">{texts.allowed}</p>;
  }
  return (
    <>
      <p>{texts.as(fullName(me))}</p>
      <p>{texts.listed(website.name)}</p>
      <p>{texts.may}</p>
      <p>{texts.beware}</p>
      <ActForm
        path="/api/v1/sites/session/allow"
        submit={texts.allow(website.host)}
        read={() => ({ asked })}
        onDone={({ address }) => {
          setIsDone(true);
          leave(address);
        }}
      >
        {null}
      </ActForm>
      <Note>{texts.other}</Note>
    </>
  );
}
