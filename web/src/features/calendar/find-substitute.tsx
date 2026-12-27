import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { LongTextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Row } from '../../ui/page.tsx';

type Session = Schemas['OfficeSession'];

/** Whether someone else can be looked for: by whoever gives the class, and by those who run it. */
function useMayAsk(studioId: string, session: Session): boolean {
  const me = useMe();
  const { now } = usePlatform();
  const id = me?.person_id;
  const isTheirs = id !== undefined && id === session.plan.instructor_id;
  const runsIt = can(me, 'schedule.edit', studioId) || can(me, 'bookings.edit', studioId);
  const isToCome =
    session.state === 'open' && now().getTime() < new Date(session.when.starts_at).getTime();
  return isToCome && session.appointment_option_id == null && (isTheirs || runsIt);
}

/** The way to ask, or, once someone did, to what came of it. */
export function Substitute({
  studioId,
  session,
  onAsk,
}: {
  studioId: string;
  session: Session;
  onAsk: () => void;
}) {
  const texts = useMessages().substitutesPage;
  const mayAsk = useMayAsk(studioId, session);
  const { outcome } = useRead('/api/v1/substitutes', { studio_id: studioId });
  if (outcome?.type !== 'ok') {
    return null;
  }
  if (outcome.value.items.some(({ session_id }) => session_id === session.session_id)) {
    return (
      <Note>
        {texts.looking}{' '}
        <Link to="/substitutes" search={{ studio: studioId }}>
          {texts.toList}
        </Link>
      </Note>
    );
  }
  return mayAsk ? (
    <Row>
      <Button quiet onPress={onAsk}>
        {texts.find}
      </Button>
    </Row>
  ) : null;
}

export function AskForSubstitute({
  studioId,
  session,
  back,
  onClose,
}: {
  studioId: string;
  session: Session;
  back: ReactNode;
  onClose: () => void;
}) {
  const messages = useMessages();
  const texts = messages.substitutesPage;
  const [asked, setAsked] = useState<number>();
  if (asked !== undefined) {
    return (
      <>
        <p role="status">{texts.asked(asked)}</p>
        <Row>
          <Link to="/substitutes" search={{ studio: studioId }}>
            {texts.toList}
          </Link>
          <Button quiet onPress={onClose}>
            {messages.close}
          </Button>
        </Row>
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/substitutes/ask"
      submit={texts.ask}
      read={(typed) => ({
        studio_id: studioId,
        session_id: session.session_id,
        note: typed.text('note'),
      })}
      onDone={(done) => {
        setAsked(done.asked);
      }}
      more={back}
    >
      <Note>{texts.askWhy}</Note>
      <LongTextField name="note" label={texts.noteField} hint={texts.noteHint} />
    </ActForm>
  );
}
