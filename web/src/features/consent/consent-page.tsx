import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm } from '../../parts/act.tsx';
import { PowerFields, readPower } from '../../parts/grants.tsx';
import { type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Facts, Note, Page } from '../../ui/page.tsx';

/** What a program put in the address. */
export type Asked = Schemas['GetAccessAsked'];
type Info = Schemas['AccessInfo'];

/** Asks a person whether a program may act for them. A visitor signs in first. */
export function ConsentPage({
  asked,
  signIn,
}: {
  asked: Asked;
  signIn: (onDone: () => void) => ReactNode;
}) {
  const messages = useMessages();
  const me = useMe();
  // Someone new still says their name after the server knows them, so the form says when it is done.
  const [isComing, setIsComing] = useState(false);
  if (me === null && !isComing) {
    setIsComing(true);
  }
  if (me === undefined && !isComing) {
    return <p role="status">{messages.loading}</p>;
  }
  if (me == null || isComing) {
    return (
      <Page title={messages.signInPage.title}>
        <p>{messages.programsPage.signIn}</p>
        {signIn(() => {
          setIsComing(false);
        })}
      </Page>
    );
  }
  return <Asking asked={asked} me={me} />;
}

function Asking({ asked, me }: { asked: Asked; me: Me }) {
  const texts = useMessages().programsPage;
  const { leave } = usePlatform();
  const reading = useRead('/api/v1/agents/asked', asked);
  const { outcome } = reading;
  const program =
    outcome?.type === 'ok' && outcome.value.type === 'ask' ? outcome.value.program : '…';
  return (
    <Page title={texts.asks(program)}>
      <Shown reading={reading}>
        {(answer) =>
          answer.type === 'ask' ? (
            <Question asked={asked} info={answer} me={me} />
          ) : (
            <>
              <p>{texts.badAsk}</p>
              <Button
                quiet
                onPress={() => {
                  leave(answer.address);
                }}
              >
                {texts.goBack}
              </Button>
            </>
          )
        }
      </Shown>
    </Page>
  );
}

function placeText(place: Schemas['ReturnPlace'], texts: Messages['programsPage']): string {
  switch (place.type) {
    case 'site':
      return place.host;
    case 'this_computer':
      return texts.thisComputer;
    case 'app':
      return texts.app(place.scheme);
  }
}

function Question({ asked, info, me }: { asked: Asked; info: Info; me: Me }) {
  const texts = useMessages().programsPage;
  const { leave } = usePlatform();
  const [isDone, setIsDone] = useState(false);
  if (isDone) {
    return <p role="status">{texts.allowed}</p>;
  }
  return (
    <>
      <p>{texts.as(fullName(me))}</p>
      <Facts
        facts={[
          ...(info.site == null ? [] : [[texts.site, info.site] as const]),
          [texts.returnsTo, placeText(info.returns_to, texts)],
        ]}
      />
      {info.site == null && <Note>{texts.noSite}</Note>}
      <p>{texts.beware}</p>
      <ActForm
        path="/api/v1/agents/allow"
        submit={texts.allow}
        read={(typed) => ({ asked, ...readPower(typed, info.scopes) })}
        onDone={({ address }) => {
          setIsDone(true);
          leave(address);
        }}
        more={
          <Button
            quiet
            onPress={() => {
              leave(info.refuse_address);
            }}
          >
            {texts.refuse}
          </Button>
        }
      >
        <PowerFields scopes={info.scopes} chosen={info.scopes} />
      </ActForm>
      <Note>{texts.never}</Note>
    </>
  );
}
