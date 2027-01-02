import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useClock } from '../../parts/clock.ts';
import { FeeNote } from '../../parts/fees.tsx';
import { useInstructors } from '../../parts/instructors.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useOptionNames } from '../../parts/option-names.ts';

type Request = Schemas['RequestInfo'];

const TWO_WEEKS = 14 * 24 * 3600 * 1000;

/** What someone asked the studio for, until it is booked or taken back. */
export function RequestsOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  const { now } = usePlatform();
  const since = new Date(now().getTime() - TWO_WEEKS);
  // What came to nothing is told for a while.
  const isShown = ({ state, expires_at }: Request): boolean =>
    state === 'new' ||
    state === 'offered' ||
    ((state === 'declined' || state === 'expired') && new Date(expires_at) > since);
  return (
    <Shown isQuiet reading={useRead('/api/v1/me/requests', { person_id: person })}>
      {({ items }) =>
        items.some(isShown) && (
          <Section title={texts.requests}>
            <List>
              {items.filter(isShown).map((request) => (
                <OneRequest key={request.request_id} request={request} person={person} />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

function OneRequest({ request, person }: { request: Request; person: string }) {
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
      {state === 'offered' && <FeeNote studioId={request.studio_id} person={person} />}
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
  const { momentIn } = useClock();
  const zone = useZone(request);
  if (zone === undefined) {
    return null;
  }
  const inText = (moment: string) => momentIn(zone, moment);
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
  const { momentIn } = useClock();
  const instructor = useInstructors()(offer.instructor_id);
  const when = momentIn(offer.time_zone, offer.when.starts_at);
  return (
    <div>
      <strong>{when}</strong> {instructor && texts.withName(instructor)}
    </div>
  );
}

/** The clock of the studio that was asked. */
function useZone({ studio_id }: Request): string | undefined {
  const { outcome } = useRead('/api/v1/studios');
  const studios = outcome?.type === 'ok' ? outcome.value.items : [];
  return studios.find((one) => one.studio_id === studio_id)?.time_zone;
}
