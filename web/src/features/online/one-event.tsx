import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { clockText, dateText, onClock } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { useCopyLanguages } from '../../parts/copy-fields.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { AnyStep, type Steps } from '../../parts/steps.tsx';
import { Badge, Entry, Facts, Item, List, Note, Row, Stack } from '../../ui/page.tsx';
import { type LiveEvent, needsOfPlan, PlanFields, readPlan, wholesOf } from './plan-form.tsx';

interface AboutEvent {
  readonly studio: Studio;
  readonly event: LiveEvent;
}

/** What it is, when, and how many come. */
function useFacts({ studio, event }: AboutEvent): string {
  const texts = useMessages().onlinePage;
  const language = useLanguage();
  const { kind, host, seats, totals, starts_at } = event;
  const taken = totals == null ? 0 : totals.signed_up - totals.cannot_come;
  const facts = [
    texts.kinds[kind],
    clockText(studio.time_zone, starts_at, language),
    ...(host == null ? [] : [texts.inHost(host.name)]),
    ...(seats == null ? [] : [texts.seats(taken, seats)]),
  ];
  return facts.join(' · ');
}

export function OneEvent({ studio, event }: AboutEvent) {
  const texts = useMessages().onlinePage;
  const title = inLanguage(event.copy, useLanguage(), useOwnLanguage())?.title ?? '…';
  const facts = useFacts({ studio, event });
  const { kind, standing, links, has_room, elsewhere } = event;
  return (
    <Entry
      actions={
        <>
          {links != null && <Links links={links} title={title} />}
          {kind === 'webinar' && <Guests studio={studio} event={event} title={title} />}
          {links != null && (
            <>
              <Change studio={studio} event={event} title={title} />
              <Stop studio={studio} event={event} title={title} />
            </>
          )}
        </>
      }
    >
      <strong>{title}</strong>{' '}
      <Badge {...(standing === 'open' && { look: 'good' })}>{texts.standings[standing]}</Badge>
      <Note>{facts}</Note>
      {links != null && !has_room && elsewhere == null && <Note>{texts.noRoom}</Note>}
      <Troubles troubles={event.troubles} />
    </Entry>
  );
}

function Troubles({ troubles }: { troubles: LiveEvent['troubles'] }) {
  const texts = useMessages().onlinePage.troubles;
  const said = (['join', 'drop', 'service'] as const).flatMap((what) => {
    const count = troubles[what] ?? 0;
    return count === 0 ? [] : [texts[what](count)];
  });
  return said.length === 0 ? null : <Note>{said.join(' · ')}</Note>;
}

function Links({ links, title }: { links: NonNullable<LiveEvent['links']>; title: string }) {
  const texts = useMessages().onlinePage;
  return (
    <>
      <a href={links.host} target="_blank" rel="noreferrer" title={texts.openNew}>
        {texts.open}
      </a>
      {links.invite != null && (
        <CopyButton
          text={links.invite}
          label={texts.inviteLink}
          said={`${texts.inviteLink}: ${title}`}
        />
      )}
      <CopyButton text={links.host} label={texts.hostLink} said={`${texts.hostLink}: ${title}`} />
      {links.helper != null && (
        <CopyButton
          text={links.helper}
          label={texts.helperLink}
          said={`${texts.helperLink}: ${title}`}
        />
      )}
    </>
  );
}

interface Titled extends AboutEvent {
  readonly title: string;
}

function Change({ studio, event, title }: Titled) {
  const texts = useMessages().onlinePage;
  return (
    <OpenForm label={texts.change} said={`${texts.change}: ${title}`} title={title}>
      {(close, cancel) => (
        <InSteps kind={event.kind}>
          {(steps) => (
            <ChangeForm
              studio={studio}
              event={event}
              steps={steps}
              onDone={close}
              cancel={cancel}
            />
          )}
        </InSteps>
      )}
    </OpenForm>
  );
}

/** Only a webinar asks enough for them. */
function InSteps({
  kind,
  children,
}: {
  kind: LiveEvent['kind'];
  children: (steps?: Steps) => ReactNode;
}) {
  const titles = useMessages().onlinePage.webinarSteps;
  return kind === 'webinar' ? <AnyStep titles={titles}>{children}</AnyStep> : children();
}

function ChangeForm({
  studio,
  event,
  steps,
  onDone,
  cancel,
}: AboutEvent & { steps: Steps | undefined; onDone: () => void; cancel: ReactNode }) {
  const texts = useMessages().onlinePage;
  const { live_event_id, kind, is_at_once, version, copy } = event;
  const about = { studio, kind, languages: useCopyLanguages(copy), isNow: is_at_once, now: event };
  return (
    <ActForm
      path="/api/v1/live/change"
      steps={steps}
      version={version}
      needs={needsOfPlan(about)}
      wholes={wholesOf(about)}
      read={(typed, seen) => ({
        studio_id: studio.studio_id,
        live_event_id,
        plan: readPlan(typed, about),
        version: seen,
      })}
      onDone={onDone}
      more={cancel}
    >
      {kind === 'webinar' && <Note>{texts.moved}</Note>}
      <PlanFields about={about} />
    </ActForm>
  );
}

function Stop({ studio, event, title }: Titled) {
  const texts = useMessages().onlinePage;
  const { live_event_id, standing, kind } = event;
  const isOn = standing === 'open';
  const label = isOn ? texts.end : texts.callOff;
  const why = kind === 'webinar' ? texts.callOffWhy : texts.callOffMeetingWhy;
  return (
    <OpenForm label={label} said={`${label}: ${title}`} title={title}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/live/stop"
          submit={label}
          read={() => ({ studio_id: studio.studio_id, live_event_id })}
          onDone={close}
          more={cancel}
        >
          <p>{isOn ? texts.endWhy : why}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}

function Guests({ studio, event, title }: Titled) {
  const texts = useMessages().onlinePage;
  return (
    <OpenForm label={texts.guests} said={`${texts.guests}: ${title}`} title={title} isShow>
      {(_, close) => (
        <Stack>
          <Numbers event={event} />
          <GuestList studio={studio} event={event} />
          <Row>{close}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function Numbers({ event: { totals, standing } }: { event: LiveEvent }) {
  const texts = useMessages().onlinePage;
  const { numbers } = texts;
  if (totals == null) {
    return null;
  }
  const { came, half_stayed, claims } = totals;
  const given = claims['given'];
  const facts: (readonly [string, string])[] = [
    [numbers.signedUp, String(totals.signed_up)],
    [numbers.cannotCome, String(totals.cannot_come)],
    [numbers.news, String(totals.said_yes_to_news)],
    ...(came == null ? [] : [[numbers.came, String(came)] as const]),
    ...(half_stayed == null ? [] : [[numbers.half, numbers.minutes(half_stayed)] as const]),
    ...(given === undefined ? [] : [[numbers.claims, String(given)] as const]),
  ];
  return (
    <>
      <Facts facts={facts} />
      {came == null && standing === 'over' && <Note>{texts.countLater}</Note>}
    </>
  );
}

function factsOf(
  guest: Schemas['LiveGuestInfo'],
  texts: Messages['onlinePage'],
  isOver: boolean,
): string[] {
  const { minutes } = guest;
  const stay = minutes == null || minutes === 0 ? texts.didNotCome : texts.stayed(minutes);
  return [
    ...(guest.cannot_come ? [texts.cannotCome] : []),
    ...(guest.said_yes_to_news ? [texts.saysNews] : []),
    ...(guest.opened && minutes == null ? [texts.opened] : []),
    ...(isOver && minutes != null ? [stay] : []),
    ...(guest.claim == null ? [] : [texts.claims[guest.claim]]),
  ];
}

function GuestList({ studio, event }: AboutEvent) {
  const texts = useMessages().onlinePage;
  const language = useLanguage();
  const { studio_id, time_zone } = studio;
  const { live_event_id } = event;
  return (
    <Shown reading={useRead('/api/v1/live/guests', { studio_id, live_event_id })}>
      {({ items, kept_until }) => (
        <>
          {items.length === 0 && <p>{texts.noGuests}</p>}
          <List>
            {items.map((guest) => (
              <Item key={guest.live_guest_id}>
                {guest.name}
                <Note>{guest.email}</Note>
                <Note>{factsOf(guest, texts, event.standing === 'over').join(' · ')}</Note>
              </Item>
            ))}
          </List>
          <Note>{texts.keptUntil(dateText(onClock(time_zone, kept_until).day, language))}</Note>
        </>
      )}
    </Shown>
  );
}
