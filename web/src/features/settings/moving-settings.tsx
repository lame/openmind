import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { type Reading, useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Code, Item, List, Note, Row, Section } from '../../ui/page.tsx';

type State = Schemas['MoveState'];
type Made = Schemas['MoveTicketMade'];

export function MovingSettings() {
  const texts = useMessages().movingPage;
  const reading = useRead('/api/v1/moves');
  const [made, setMade] = useState<Made | null>(null);
  return (
    <Section title={texts.title}>
      {made !== null && <Ticket made={made} />}
      <Body reading={reading} onMade={setMade} />
    </Section>
  );
}

function Ticket({ made }: { made: Made }) {
  const texts = useMessages().movingPage;
  const language = useLanguage();
  const { ticket, ends_at } = made;
  return (
    <Section title={texts.ticketTitle}>
      <Code>{ticket}</Code>
      <CopyButton text={ticket} label={texts.copyTicket} />
      <p role="status">{texts.ticketOnce}</p>
      <Note>{texts.ticketUntil(momentText(ends_at, language))}</Note>
      <Note>{texts.ticketHow}</Note>
    </Section>
  );
}

function Body({
  reading,
  onMade,
}: {
  reading: Reading<State>;
  onMade: (made: Made | null) => void;
}) {
  const messages = useMessages();
  const { outcome } = reading;
  if (outcome === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (outcome.type === 'ok') {
    return <Standing state={outcome.value} onMade={onMade} />;
  }
  if (outcome.type === 'problem' && outcome.problem.code === 'not_found') {
    return <Start onMade={onMade} />;
  }
  return <Shown reading={reading}>{() => null}</Shown>;
}

function Start({ onMade }: { onMade: (made: Made | null) => void }) {
  const texts = useMessages().movingPage;
  return (
    <>
      <p>{texts.whatMoves}</p>
      <p>{texts.chargedOnce}</p>
      <p>{texts.standsStill}</p>
      <p>{texts.oldLeads}</p>
      <Alert>{texts.warning}</Alert>
      <ActButton path="/api/v1/moves/ticket" input={{}} onDone={onMade}>
        {texts.makeTicket}
      </ActButton>
    </>
  );
}

function Standing({ state, onMade }: { state: State; onMade: (made: Made | null) => void }) {
  switch (state.state) {
    case 'open':
      return <Open state={state} onMade={onMade} />;
    case 'taken':
      return <Taken state={state} />;
    case 'stopping':
    case 'stopped':
      return <Stopping state={state} />;
    case 'moved':
      return <Moved state={state} />;
  }
}

function Open({ state, onMade }: { state: State; onMade: (made: Made | null) => void }) {
  const texts = useMessages().movingPage;
  const language = useLanguage();
  const since = state.made_at == null ? texts.unknownTime : momentText(state.made_at, language);
  const until = state.ends_at == null ? texts.unknownTime : momentText(state.ends_at, language);
  return (
    <>
      <p>{texts.openState(since, until)}</p>
      <Row>
        <ActButton
          path="/api/v1/moves/end"
          input={{}}
          onDone={() => {
            onMade(null);
          }}
        >
          {texts.endTicket}
        </ActButton>
        <OpenForm label={texts.makeNewTicket}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/moves/ticket"
              read={() => ({})}
              submit={texts.makeNewTicket}
              onDone={(made) => {
                close();
                onMade(made);
              }}
              more={cancel}
            >
              <p>{texts.newTicketWhy}</p>
            </ActForm>
          )}
        </OpenForm>
      </Row>
      <Before state={state} />
    </>
  );
}

function Taken({ state }: { state: State }) {
  const texts = useMessages().movingPage;
  const language = useLanguage();
  const by = state.taken_by ?? texts.unknownAddress;
  const at = state.taken_at == null ? texts.unknownTime : momentText(state.taken_at, language);
  return (
    <>
      <p>{texts.takenState(by, at)}</p>
      <Alert>{texts.takenWarning}</Alert>
      <OpenForm label={texts.endMove} title={texts.endMove}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/moves/end"
            read={() => ({})}
            submit={texts.endMove}
            onDone={close}
            more={cancel}
          >
            <p>{texts.endMoveWhy}</p>
          </ActForm>
        )}
      </OpenForm>
      <Before state={state} />
    </>
  );
}

function Stopping({ state }: { state: State }) {
  const texts = useMessages().movingPage;
  const language = useLanguage();
  const until = state.stop == null ? texts.unknownTime : momentText(state.stop.until, language);
  return <p>{texts.stoppingState(until)}</p>;
}

function Moved({ state }: { state: State }) {
  const texts = useMessages().movingPage;
  return <p>{texts.movedState(state.taken_by ?? texts.unknownAddress)}</p>;
}

function Before({ state }: { state: State }) {
  const texts = useMessages().movingPage;
  const { passkey_only_people, settings_at_cloudflare } = state;
  return (
    <Section title={texts.before}>
      {passkey_only_people.length > 0 && (
        <>
          <p>{texts.passkeyWhy}</p>
          <List>
            {passkey_only_people.map((name, place) => (
              <Item key={`${name} ${String(place)}`}>{name}</Item>
            ))}
          </List>
        </>
      )}
      {settings_at_cloudflare.length > 0 && (
        <>
          <p>{texts.cloudflareWhy}</p>
          <List>
            {settings_at_cloudflare.map((name) => (
              <Item key={name}>{name}</Item>
            ))}
          </List>
        </>
      )}
      <List>
        <Item>{texts.beforeSignIn}</Item>
        <Item>{texts.beforeWebsites}</Item>
        <Item>{texts.beforeNumbers}</Item>
      </List>
    </Section>
  );
}
