import { useLocation } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Tick } from '../../ui/field.tsx';
import { Alert, Button, Note, Row, Section } from '../../ui/page.tsx';
import { SecondStep } from './second-step.tsx';

type Answer = Schemas['SignInAnswer'];

type Step =
  | { readonly at: 'start' }
  | { readonly at: 'code'; readonly email: string; readonly sent: Schemas['CodeSent'] }
  | { readonly at: 'password' }
  | { readonly at: 'second'; readonly step: Schemas['SecondStep'] }
  | { readonly at: 'name' };

/** Every way to sign in, one step at a time. Each step after the first starts in its first field. */
export function SignIn({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState<Step>({ at: 'start' });
  const place = useRef<HTMLDivElement>(null);
  const shown = useRef(step.at);
  useEffect(() => {
    if (shown.current !== step.at) {
      shown.current = step.at;
      place.current?.querySelector('input')?.focus();
    }
  }, [step.at]);
  return (
    <div ref={place}>
      <OneStep step={step} setStep={setStep} onDone={onDone} />
    </div>
  );
}

function OneStep({
  step,
  setStep,
  onDone,
}: {
  step: Step;
  setStep: (step: Step) => void;
  onDone: () => void;
}) {
  const startOver = () => {
    setStep({ at: 'start' });
  };
  const onAnswer = (answer: Answer) => {
    if (answer.type === 'second_step') {
      setStep({ at: 'second', step: answer });
    } else if (answer.needs_name) {
      setStep({ at: 'name' });
    } else {
      onDone();
    }
  };
  switch (step.at) {
    case 'start':
      return <Start onStep={setStep} onAnswer={onAnswer} />;
    case 'code':
      return <CodeStep {...step} onAnswer={onAnswer} onStartOver={startOver} />;
    case 'password':
      return <PasswordStep onAnswer={onAnswer} onStartOver={startOver} />;
    case 'second':
      return (
        <SecondStep step={step.step} onDone={onDone} more={<StartOver onPress={startOver} />} />
      );
    case 'name':
      return <NameStep onDone={onDone} />;
  }
}

function StartOver({ onPress }: { onPress: () => void }) {
  const messages = useMessages();
  return (
    <Button quiet onPress={onPress}>
      {messages.signInPage.startOver}
    </Button>
  );
}

function Start({
  onStep,
  onAnswer,
}: {
  onStep: (step: Step) => void;
  onAnswer: (answer: Answer) => void;
}) {
  const texts = useMessages().signInPage;
  const language = useLanguage();
  const sending = useAct('/api/v1/auth/email/start');
  const send = async (email: string) => {
    const outcome = await sending.act({ email, language });
    if (outcome.type === 'ok') {
      onStep({ at: 'code', email, sent: outcome.value });
    }
  };
  return (
    <>
      <Form
        acting={sending}
        submit={texts.sendCode}
        onSend={(typed) => void send(typed.text('email'))}
      >
        <TextField
          name="email"
          type="email"
          label={texts.email}
          autoComplete="username webauthn"
          required
        />
      </Form>
      <Section title={texts.otherWays}>
        <Row>
          <PasskeyButton onAnswer={onAnswer} />
          <Button
            quiet
            onPress={() => {
              onStep({ at: 'password' });
            }}
          >
            {texts.withPassword}
          </Button>
          <Services />
        </Row>
      </Section>
    </>
  );
}

function PasskeyButton({ onAnswer }: { onAnswer: (answer: Answer) => void }) {
  const texts = useMessages().signInPage;
  const { passkeys } = usePlatform();
  const starting = useAct('/api/v1/auth/passkey/start');
  const finishing = useAct('/api/v1/auth/passkey/finish');
  const [wasClosed, setWasClosed] = useState(false);
  if (!passkeys.works) {
    return null;
  }
  const use = async () => {
    setWasClosed(false);
    const started = await starting.act({});
    if (started.type !== 'ok') {
      return;
    }
    const passkey = await passkeys.use(started.value.passkey);
    if (passkey === null) {
      setWasClosed(true);
      return;
    }
    const { challenge_id } = started.value;
    const outcome = await finishing.act({ challenge_id, passkey, client: 'web' });
    if (outcome.type === 'ok') {
      onAnswer({ type: 'signed_in', ...outcome.value });
    }
  };
  return (
    <>
      <Button quiet busy={starting.busy || finishing.busy} onPress={() => void use()}>
        {texts.withPasskey}
      </Button>
      {wasClosed && <Alert>{texts.noPasskey}</Alert>}
      <Failed failure={starting.failure ?? finishing.failure} />
    </>
  );
}

/** The name under which this tab keeps what finishes a sign-in at another service. */
export const KEPT = 'outside-sign-in';
/** And where the person goes on afterwards. */
export const GO_ON = 'go-on';

/** The page that sent the person to sign in, if it is one of ours. */
export function cameFrom(search: string, origin: string): string {
  const asked = new URLSearchParams(search).get('to') ?? '/';
  const address = URL.canParse(asked, origin) ? new URL(asked, origin) : null;
  return address?.origin === origin ? `${address.pathname}${address.search}` : '/';
}

function Services(): ReactNode {
  const texts = useMessages().signInPage;
  const platform = usePlatform();
  const { pathname, href, searchStr } = useLocation();
  const { outcome } = useRead('/api/instance');
  const starting = useAct('/api/v1/auth/outside/start');
  const services = outcome?.type === 'ok' ? outcome.value.sign_in_with : [];
  const go = async (provider: Schemas['Provider']) => {
    const started = await starting.act({ provider });
    if (started.type === 'ok') {
      platform.kept.put(KEPT, started.value.browser_secret);
      platform.kept.put(
        GO_ON,
        pathname === '/sign-in' ? cameFrom(searchStr, platform.origin) : href,
      );
      platform.leave(started.value.address);
    }
  };
  return (
    <>
      {services.map(({ provider, name }) => (
        <Button key={provider} quiet busy={starting.busy} onPress={() => void go(provider)}>
          {texts.withService(name)}
        </Button>
      ))}
      <Failed failure={starting.failure} />
    </>
  );
}

function CodeStep({
  email,
  sent,
  onAnswer,
  onStartOver,
}: {
  email: string;
  sent: Schemas['CodeSent'];
  onAnswer: (answer: Answer) => void;
  onStartOver: () => void;
}) {
  const texts = useMessages().signInPage;
  const finishing = useAct('/api/v1/auth/email/finish');
  const finish = async (code: string) => {
    const { challenge_id } = sent;
    const outcome = await finishing.act({ challenge_id, code, client: 'web' });
    if (outcome.type === 'ok') {
      onAnswer(outcome.value);
    }
  };
  return (
    <>
      <p role="status">{texts.codeSent(email, sent.minutes)}</p>
      <Form
        acting={finishing}
        submit={texts.goOn}
        onSend={(typed) => void finish(typed.text('code'))}
        more={<StartOver onPress={onStartOver} />}
      >
        <TextField
          name="code"
          required
          label={texts.code}
          hint={texts.codeHint}
          inputMode="numeric"
          autoComplete="one-time-code"
        />
      </Form>
    </>
  );
}

function PasswordStep({
  onAnswer,
  onStartOver,
}: {
  onAnswer: (answer: Answer) => void;
  onStartOver: () => void;
}) {
  const texts = useMessages().signInPage;
  const signing = useAct('/api/v1/auth/password/sign-in');
  const sign = async (email: string, password: string) => {
    const outcome = await signing.act({ email, password, client: 'web' });
    if (outcome.type === 'ok') {
      onAnswer(outcome.value);
    }
  };
  return (
    <Form
      acting={signing}
      submit={texts.goOn}
      onSend={(typed) => void sign(typed.text('email'), typed.exact('password'))}
      more={<StartOver onPress={onStartOver} />}
    >
      <TextField name="email" type="email" label={texts.email} autoComplete="username" required />
      <TextField
        name="password"
        required
        type="password"
        label={texts.password}
        autoComplete="current-password"
      />
    </Form>
  );
}

/** For someone who comes for the first time. */
export function NameStep({ onDone }: { onDone: () => void }) {
  const { signInPage: texts, emailsPage } = useMessages();
  const naming = useAct('/api/v1/me/update');
  const agreeing = useAct('/api/v1/me/consents/set');
  const saidYes = useRef(false);
  const save = async (typed: Typed) => {
    const marketing_email = typed.isOn('marketing_email');
    // First, because this step can be gone as soon as there is a name. An empty box is no answer,
    // but it takes back a yes from an earlier try.
    if (marketing_email || saidYes.current) {
      saidYes.current = true;
      const agreed = await agreeing.act({ marketing_email });
      if (agreed.type !== 'ok') {
        return;
      }
    }
    const [given_name, family_name] = [typed.text('given_name'), typed.text('family_name')];
    const outcome = await naming.act({ given_name, family_name });
    if (outcome.type === 'ok') {
      onDone();
    }
  };
  return (
    <>
      <Note>{texts.yourName}</Note>
      <Form
        acting={{
          busy: agreeing.busy || naming.busy,
          failure: agreeing.failure ?? naming.failure,
        }}
        submit={texts.goOn}
        onSend={(typed) => void save(typed)}
      >
        <TextField name="given_name" label={texts.givenName} autoComplete="given-name" required />
        <TextField name="family_name" label={texts.familyName} autoComplete="family-name" />
        <Tick name="marketing_email" label={emailsPage.wantIt} on={false} />
      </Form>
    </>
  );
}
