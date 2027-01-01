import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { clockText, dateText, momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useLateTexts } from '../../parts/late.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { OwnStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions } from '../../parts/staff.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useState } from 'react';

/** What a client has booked, for staff. The latest ten of what is over are enough here. */
export function BookingsOf({ person }: { person: string }) {
  const texts = useMessages().deskPage;
  return (
    <Section title={texts.bookings}>
      <Shown reading={useRead('/api/v1/people/bookings', { person_id: person })}>
        {({ coming, past }) => {
          const all = [...coming, ...past.slice(0, 10)];
          return all.length === 0 ? (
            <p>{texts.noBookings}</p>
          ) : (
            <List>
              {all.map((visit) => (
                <OneVisit key={visit.booking_id} visit={visit} />
              ))}
            </List>
          );
        }}
      </Shown>
    </Section>
  );
}

/** What they did in the system before this one. Most studios have none. */
export function PastVisitsOf({ person }: { person: string }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  const { outcome } = useRead('/api/v1/people/past-visits', {
    person_id: person,
  });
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
  const messages = useMessages();
  const texts = messages.deskPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const { cost } = useLateTexts();
  const facts = [
    visit.session_cancelled ? messages.bookingPage.offByStudio : texts.states[visit.state],
    visit.payment === 'open' &&
      (visit.paid_from == null
        ? texts.toPay
        : texts.paidFrom(clockText(visit.time_zone, visit.paid_from, language))),
    visit.payment === 'bill' && texts.billed,
    visit.payment === 'deposit' && texts.hasDeposit,
    visit.late != null && cost(visit.late, visit.time_zone),
  ];
  return (
    <Item>
      {nameOfOption(visit.appointment_option_id) ?? nameOf(visit.service_id)}
      <Note>
        {[clockText(visit.time_zone, visit.when.starts_at, language), ...facts]
          .filter(Boolean)
          .join(' · ')}
      </Note>
    </Item>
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
