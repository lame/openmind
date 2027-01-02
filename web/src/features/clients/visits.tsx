import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { clockText, dateText, momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useLateTexts } from '../../parts/late.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { can, useMe } from '../../parts/me.ts';
import { OwnStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions } from '../../parts/staff.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useState } from 'react';

/** What a client has booked, for staff. */
export function BookingsOf({ person }: { person: string }) {
  const { bookingPage, deskPage } = useMessages();
  return (
    <Shown reading={useRead('/api/v1/people/bookings', { person_id: person })}>
      {({ coming, past }) => (
        <>
          <Section title={bookingPage.coming}>
            {coming.length === 0 ? <p>{deskPage.noBookings}</p> : <Visits visits={coming} />}
          </Section>
          {past.length > 0 && (
            <Section title={bookingPage.past}>
              <Visits visits={past} />
            </Section>
          )}
        </>
      )}
    </Shown>
  );
}

function Visits({ visits }: { visits: readonly Schemas['Visit'][] }) {
  return (
    <List>
      {visits.map((visit) => (
        <OneVisit key={visit.booking_id} visit={visit} />
      ))}
    </List>
  );
}

/** What they did in the system before this one. Most studios have none. */
export function PastVisitsOf({ person }: { person: string }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  const { outcome } = useRead('/api/v1/people/past-visits', { person_id: person });
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  return (
    items.length > 0 && (
      <Section title={texts.pastVisits}>
        <List>
          {items.map(({ day, service, instructor, outcome: how }, place) => (
            <Item key={place}>
              {service}
              <Note>
                {[dateText(day, language), instructor, texts.outcomes[how]]
                  .filter(Boolean)
                  .join(' · ')}
              </Note>
            </Item>
          ))}
        </List>
      </Section>
    )
  );
}

function OneVisit({ visit }: { visit: Schemas['Visit'] }) {
  const language = useLanguage();
  const facts = useFacts(visit);
  return (
    <Item>
      <ToClass visit={visit} />
      <Note>
        {[clockText(visit.time_zone, visit.when.starts_at, language), ...facts]
          .filter(Boolean)
          .join(' · ')}
      </Note>
    </Item>
  );
}

/** How it stands, and what is still to be paid. */
function useFacts(visit: Schemas['Visit']): readonly (string | false)[] {
  const messages = useMessages();
  const texts = messages.deskPage;
  const language = useLanguage();
  const { cost } = useLateTexts();
  return [
    visit.session_cancelled ? messages.bookingPage.offByStudio : texts.states[visit.state],
    visit.payment === 'open' &&
      (visit.paid_from == null
        ? texts.toPay
        : texts.paidFrom(clockText(visit.time_zone, visit.paid_from, language))),
    visit.payment === 'bill' && texts.billed,
    visit.payment === 'deposit' && texts.hasDeposit,
    visit.late != null && cost(visit.late, visit.time_zone),
  ];
}

/** The name of the class, and for whoever works the desk there, the way to who comes. */
function ToClass({ visit }: { visit: Schemas['Visit'] }) {
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const worksDesk = can(useMe(), 'bookings.edit', visit.studio_id);
  const places = useRead('/api/v1/places').outcome;
  const all = places?.type === 'ok' ? places.value.items : [];
  // The desk shows no day of a studio that has closed.
  const isOpen = all.some(
    ({ studio, state }) => studio.studio_id === visit.studio_id && state !== 'closed',
  );
  const name = nameOfOption(visit.appointment_option_id) ?? nameOf(visit.service_id);
  const { studio_id: studio, session_id: session } = visit;
  return worksDesk && isOpen ? (
    <Link to="/today" search={{ studio, day: visit.when.day, session }}>
      {name}
    </Link>
  ) : (
    name
  );
}

/** Which forms are there, and which are missing. What was answered is not shown in passing. */
export function FormsOf({ person }: { person: string }) {
  const [studio, setStudio] = useState<string>();
  return (
    <OwnStudio chosen={studio} onPick={setStudio}>
      {({ studio_id }) => <FormsAt key={studio_id} studio={studio_id} person={person} />}
    </OwnStudio>
  );
}

function FormsAt({ studio, person }: { studio: string; person: string }) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const about = { studio_id: studio, person_id: person };
  return (
    <Shown isQuiet missing={null} reading={useRead('/api/v1/people/forms', about)}>
      {(forms) =>
        forms.missing.length + forms.signed.length > 0 && (
          <Section title={texts.forms}>
            <List>
              {forms.missing.map(({ form_id, edition, title }) => (
                <Item
                  key={form_id}
                  actions={
                    <ActButton
                      path="/api/v1/people/forms/on-paper"
                      input={{ ...about, form_id, edition }}
                    >
                      {texts.onPaper}
                    </ActButton>
                  }
                >
                  {inLanguage(title, language, own)}
                  <Note>{texts.missing}</Note>
                </Item>
              ))}
              {forms.signed.map((form) => (
                <Item key={form.form_answer_id}>
                  {inLanguage(form.title, language, own)}
                  <Note>
                    {[
                      texts.signedOn(momentText(form.signed_at, language)),
                      form.on_paper && texts.paper,
                      !form.counts && texts.over,
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </Note>
                </Item>
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}
