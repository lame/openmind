import { useState } from 'react';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Page, Row } from '../../ui/page.tsx';

export type SignOutAsked = NonNullable<ReadInput<'/api/v1/sites/openid/sign-out'>[0]>;

/**
 * A website signed someone out and sent them here. It asks, because any page of the web can send
 * someone to this address.
 */
export function OpenIdSignOutPage({ asked }: { asked: SignOutAsked }) {
  const texts = useMessages().openIdPage;
  return (
    <Page title={texts.leaveTitle}>
      <Shown reading={useRead('/api/v1/sites/openid/sign-out', asked)}>
        {(website) => <Question website={website} />}
      </Shown>
    </Page>
  );
}

function Question({ website }: { website: Schemas['OpenIdSignOut'] }) {
  const messages = useMessages();
  const texts = messages.openIdPage;
  const me = useMe();
  const { leave } = usePlatform();
  const [isOut, setIsOut] = useState(false);
  const { name, address } = website;
  if (me === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  const back = address != null && (
    <Button
      quiet
      onPress={() => {
        leave(address);
      }}
    >
      {name == null ? texts.back : texts.backTo(name)}
    </Button>
  );
  if (me === null || isOut) {
    return (
      <>
        <p role="status">{texts.isOut}</p>
        {back}
      </>
    );
  }
  return (
    <>
      <p>{texts.leaveToo}</p>
      <Row>
        <ActButton
          path="/api/v1/auth/sign-out"
          input={{}}
          onDone={() => {
            setIsOut(true);
            if (address != null) {
              leave(address);
            }
          }}
        >
          {messages.accountPage.signOut}
        </ActButton>
        {back}
      </Row>
    </>
  );
}
