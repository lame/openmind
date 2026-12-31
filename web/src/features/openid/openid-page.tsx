import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { type Me, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Page, Row } from '../../ui/page.tsx';

/** What the website put in the address. */
export type Asked = Schemas['GetOpenIdAsked'];

interface Entry {
  /** `onDone` is called once someone signed in on this very page. */
  readonly signIn: (onDone: () => void) => ReactNode;
  /** For someone new. */
  readonly name: ReactNode;
}

/**
 * Signs a person in on a website of the studio that has its own server. Whoever is signed in here
 * already is asked first, because a website could send somebody here without their asking.
 */
export function OpenIdPage({ asked, ...entry }: { asked: Asked } & Entry) {
  const texts = useMessages().openIdPage;
  const reading = useRead('/api/v1/sites/openid/asked', asked);
  const { outcome } = reading;
  const host =
    outcome?.type === 'ok' && outcome.value.type === 'ask' ? outcome.value.host : undefined;
  return (
    <Page title={host === undefined ? texts.title : texts.asks(host)}>
      <Shown reading={reading}>
        {(answer) =>
          answer.type === 'ask' ? (
            <Question asked={asked} question={answer} {...entry} />
          ) : (
            <GoBack address={answer.address} />
          )
        }
      </Shown>
    </Page>
  );
}

/** Once, and also when the page is drawn again meanwhile. */
function GoBack({ address }: { address: string }) {
  const texts = useMessages().openIdPage;
  const { leave } = usePlatform();
  const isGone = useRef(false);
  useEffect(() => {
    if (!isGone.current) {
      isGone.current = true;
      leave(address);
    }
  }, [address, leave]);
  return <p role="status">{texts.onYourWay}</p>;
}

function Question({
  asked,
  question,
  ...entry
}: { asked: Asked; question: Schemas['OpenIdQuestion'] } & Entry) {
  const messages = useMessages();
  const texts = messages.openIdPage;
  const me = useMe();
  if (me === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  return (
    <>
      <p>{texts.listed(question.name)}</p>
      <p>{texts.sees}</p>
      <List>
        {question.scopes.map((scope) => (
          <Item key={scope}>{texts.scopes[scope]}</Item>
        ))}
      </List>
      <Steps asked={asked} question={question} me={me} {...entry} />
    </>
  );
}

function Steps({
  asked,
  question,
  me,
  signIn,
  name,
}: { asked: Asked; question: Schemas['OpenIdQuestion']; me: Me | null } & Entry) {
  const texts = useMessages().openIdPage;
  // They read what the website will see and signed in below it. That is a yes, so nobody asks twice.
  // Whoever came in by another tab, or was only slow to be known, has said nothing yet.
  const [hasSignedIn, setHasSignedIn] = useState(false);
  if (me === null || question.sign_in_again) {
    return (
      <>
        <p>{me === null ? texts.signIn : texts.signInAgain}</p>
        {signIn(() => {
          setHasSignedIn(true);
        })}
        <Refuse address={question.refuse} />
      </>
    );
  }
  return me.given_name === '' ? (
    name
  ) : (
    <Answer
      asked={asked}
      question={question}
      me={me}
      isAtOnce={hasSignedIn}
      onSignedOut={() => {
        setHasSignedIn(false);
      }}
    />
  );
}

function Refuse({ address }: { address: string }) {
  const texts = useMessages().openIdPage;
  const { leave } = usePlatform();
  return (
    <Button
      quiet
      onPress={() => {
        leave(address);
      }}
    >
      {texts.refuse}
    </Button>
  );
}

function Answer({
  asked,
  question,
  me,
  isAtOnce,
  onSignedOut,
}: {
  asked: Asked;
  question: Schemas['OpenIdQuestion'];
  me: Me;
  isAtOnce: boolean;
  onSignedOut: () => void;
}) {
  const texts = useMessages().openIdPage;
  const allowing = useAct('/api/v1/sites/openid/allow');
  const [address, setAddress] = useState<string>();
  const hasBegun = useRef(false);
  const allow = async () => {
    const outcome = await allowing.act({ asked });
    if (outcome.type === 'ok') {
      setAddress(outcome.value.address);
    }
  };
  useEffect(() => {
    if (isAtOnce && !hasBegun.current) {
      hasBegun.current = true;
      void allow();
    }
  });
  if (address !== undefined) {
    return <GoBack address={address} />;
  }
  return (
    <>
      <p>{texts.as(fullName(me))}</p>
      <Failed failure={allowing.failure} />
      <Row>
        <Button busy={allowing.busy} onPress={() => void allow()}>
          {texts.allow(question.host)}
        </Button>
        <Refuse address={question.refuse} />
        <ActButton path="/api/v1/auth/sign-out" input={{}} onDone={onSignedOut}>
          {texts.notMe}
        </ActButton>
      </Row>
      <Note>{texts.beware}</Note>
    </>
  );
}
