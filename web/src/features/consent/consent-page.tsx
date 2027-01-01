import { Link, useLocation } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { PowerFields, readPower } from '../../parts/grants.tsx';
import { type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Facts, Note, Page } from '../../ui/page.tsx';

/** Shows the code that a person types into a program which can't open a browser. */
export function CodePage({ code }: { code: string }) {
  const texts = useMessages().programsPage;
  return code === '' ? (
    <Page title={texts.noCodeTitle}>
      <p>{texts.noCode}</p>
    </Page>
  ) : (
    <Page title={texts.codeTitle}>
      <p>{texts.typeCode}</p>
      <p>
        <code>{code}</code>
      </p>
      <CopyButton text={code} label={texts.copyCode} />
      <Note>{texts.keepCode}</Note>
    </Page>
  );
}

/** What a program put in the address. */
export type Asked = Schemas['GetAccessAsked'];
type Info = Schemas['AccessInfo'];

/** Asks a person whether a program may act for them. A visitor signs in first. */
export function ConsentPage({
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
        <p>{messages.programsPage.signIn}</p>
        {signIn}
      </Page>
    );
  }
  if (me.given_name === '') {
    return <Page title={messages.signInPage.title}>{name}</Page>;
  }
  return me.needs_second_factor ? <SecondFirst /> : <Asking asked={asked} me={me} />;
}

/** What a program may do for someone who works here is theirs to say only with both factors. */
function SecondFirst() {
  const messages = useMessages();
  const { pathname, searchStr } = useLocation();
  return (
    <Page title={messages.accountPage.staffSide.title}>
      <p>{messages.programsPage.secondFirst}</p>
      <Link to="/staff-side" search={{ to: `${pathname}${searchStr}` }}>
        {messages.signInPage.goOn}
      </Link>
    </Page>
  );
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
    case 'shown_code':
      return texts.shownCode;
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
      {info.site == null && <Note>{info.is_built_in ? texts.builtIn : texts.noSite}</Note>}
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
