import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import { type Reading, useIsReading, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { CopyButton } from '../../parts/copy-button.tsx';
import type { Me } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Onward, Page, Section } from '../../ui/page.tsx';
import { Authenticator, RecoveryCodes } from './authenticator.tsx';
import { AddPasskey } from './passkeys.tsx';

type OnCodes = (codes: readonly string[]) => void;

/** Leads a member of staff through a second factor before the staff side opens. */
export function StaffSidePage({
  again,
  signIn,
  onDone,
  onLater,
}: {
  /** Shows the second step for someone who already has a factor. */
  again: (onDone: () => void) => ReactNode;
  signIn: ReactNode;
  onDone: () => void;
  onLater: () => void;
}) {
  const texts = useMessages().accountPage;
  // Above the reading of the person, so that a new answer never drops codes shown only once.
  const [codes, setCodes] = useState<readonly string[]>([]);
  const reading = useRead('/api/v1/me');
  return (
    <Page title={texts.staffSide.title}>
      {codes.length > 0 ? (
        <Codes codes={codes} onDone={onDone} />
      ) : (
        <Body
          reading={reading}
          again={again}
          signIn={signIn}
          onDone={onDone}
          onLater={onLater}
          onCodes={setCodes}
        />
      )}
    </Page>
  );
}

function Codes({ codes, onDone }: { codes: readonly string[]; onDone: () => void }) {
  const texts = useMessages().accountPage;
  return (
    <Section title={texts.recovery}>
      <Note>{texts.recoveryWhy}</Note>
      <RecoveryCodes codes={codes} />
      <CopyButton text={codes.join('\n')} label={texts.staffSide.copyCodes} />
      <Button onPress={onDone}>{texts.staffSide.kept}</Button>
    </Section>
  );
}

function Body({
  reading,
  again,
  signIn,
  onDone,
  onLater,
  onCodes,
}: {
  reading: Reading<Me>;
  again: (onDone: () => void) => ReactNode;
  signIn: ReactNode;
  onDone: () => void;
  onLater: () => void;
  onCodes: OnCodes;
}) {
  const messages = useMessages();
  const texts = messages.accountPage;
  const { outcome } = reading;
  if (outcome === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (outcome.type === 'problem' && outcome.problem.code === 'needs_sign_in') {
    return (
      <>
        {signIn}
        <Later onLater={onLater} />
      </>
    );
  }
  if (outcome.type !== 'ok') {
    return (
      <>
        <Shown reading={reading}>{() => null}</Shown>
        <Later onLater={onLater} />
      </>
    );
  }
  const me = outcome.value;
  if (!me.needs_second_factor) {
    return <IsOn onDone={onDone} />;
  }
  if (me.second_ways.length > 0) {
    return (
      <>
        <Note>{texts.staffSide.oneMoreStep}</Note>
        {again(onDone)}
        <Later onLater={onLater} />
      </>
    );
  }
  return <FirstFactor me={me} onCodes={onCodes} onLater={onLater} />;
}

function IsOn({ onDone }: { onDone: () => void }) {
  const messages = useMessages();
  const texts = messages.accountPage;
  // The new factor may be known here before its codes are. Nobody should leave without them.
  if (useIsReading()) {
    return <p role="status">{messages.loading}</p>;
  }
  return (
    <>
      <Note>{texts.staffSide.isOn}</Note>
      <Button onPress={onDone}>{texts.staffSide.goOn}</Button>
      <Onward>
        <Link to="/account">{texts.staffSide.newCodes}</Link>
      </Onward>
    </>
  );
}

function Later({ onLater }: { onLater: () => void }) {
  const texts = useMessages().accountPage;
  return (
    <Button quiet onPress={onLater}>
      {texts.staffSide.later}
    </Button>
  );
}

function FirstFactor({ me, onCodes, onLater }: { me: Me; onCodes: OnCodes; onLater: () => void }) {
  const texts = useMessages().accountPage;
  const { passkeys } = usePlatform();
  return (
    <>
      <Note>{texts.staffSide.twoWays}</Note>
      {passkeys.works && (
        <Section title={texts.passkeys}>
          <Note>{texts.passkeysWhy}</Note>
          <AddPasskey onCodes={onCodes} />
        </Section>
      )}
      <Authenticator me={me} onCodes={onCodes} />
      <Later onLater={onLater} />
    </>
  );
}
