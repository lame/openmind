import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { clockText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useInstructors } from '../../parts/instructors.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useOptionNames } from './options.ts';

type Request = Schemas['RequestInfo'];

/** What someone asked the studio for, until it is booked or taken back. */
export function RequestsOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  const { outcome } = useRead('/api/v1/me/requests', { person_id: person });
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  const open = items.filter(({ state }) => state !== 'agreed' && state !== 'withdrawn');
  return open.length === 0 ? null : (
    <Section title={texts.requests}>
      <List>
        {open.map((request) => (
          <OneRequest key={request.request_id} request={request} />
        ))}
      </List>
    </Section>
  );
}

function OneRequest({ request }: { request: Request }) {
  const texts = useMessages().bookingPage;
  const nameOf = useOptionNames();
  const { state, offer, note } = request;
  const isOpen = state === 'new' || state === 'offered';
  return (
    <Item actions={isOpen && <Answer request={request} />}>
      <strong>{nameOf(request)}</strong>
      <div>{texts.answers[state]}</div>
      {state === 'offered' && offer != null && <Offer offer={offer} />}
      {note !== '' && <Note>{note}</Note>}
      {isOpen && <Until request={request} />}
    </Item>
  );
}

function Answer({ request: { request_id, version, state } }: { request: Request }) {
  const texts = useMessages().bookingPage;
  return (
    <>
      {state === 'offered' && (
        <ActButton
          path="/api/v1/appointments/requests/accept"
          input={{ request_id, version, pass_id: null }}
        >
          {texts.accept}
        </ActButton>
      )}
      <ActButton path="/api/v1/appointments/requests/withdraw" input={{ request_id }}>
        {state === 'offered' ? texts.sayNo : texts.takeBack}
      </ActButton>
    </>
  );
}

/** Whose turn it is, and until when. */
function Until({ request }: { request: Request }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const zone = useZone(request);
  const inText = (moment: string) => clockText(zone, moment, language);
  const by = inText(request.expires_at);
  return request.state === 'new' ? (
    <Note>
      {request.times.map(inText).join(' · ')} {texts.studioAnswersBy(by)}
    </Note>
  ) : (
    <Note>{texts.answerBy(by)}</Note>
  );
}

function Offer({ offer }: { offer: Schemas['OfferedTime'] }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const instructor = useInstructors()(offer.instructor_id);
  const when = clockText(offer.time_zone, offer.when.starts_at, language);
  return (
    <div>
      <strong>{when}</strong> {instructor && texts.withName(instructor)}
    </div>
  );
}

/** The clock of the studio that was asked. */
function useZone({ studio_id }: Request): string {
  const { outcome } = useRead('/api/v1/studios');
  const studios = outcome?.type === 'ok' ? outcome.value.items : [];
  return studios.find((one) => one.studio_id === studio_id)?.time_zone ?? 'UTC';
}
