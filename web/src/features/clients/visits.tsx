import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { clockText, dateText, momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useLateTexts } from '../../parts/late.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { OpenFilled } from '../../parts/filled-form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OwnStudio } from '../../parts/own-studios.tsx';
import { ScanPaper } from '../../parts/scan-paper.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions } from '../../parts/staff.ts';
import { Tick } from '../../ui/field.tsx';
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
export function FormsOf({ person, name }: { person: string; name: string }) {
  const [studio, setStudio] = useState<string>();
  return (
    <OwnStudio chosen={studio} onPick={setStudio}>
      {({ studio_id }) => (
        <FormsAt key={studio_id} studio={studio_id} person={person} name={name} />
      )}
    </OwnStudio>
  );
}

function FormsAt({ studio, person, name }: { studio: string; person: string; name: string }) {
  const texts = useMessages().deskPage;
  const me = useMe();
  const may = can(me, 'bookings.edit', studio);
  const mayRemove = can(me, 'people.sensitive', studio);
  const about = { studio_id: studio, person_id: person };
  return (
    <Shown isQuiet missing={null} reading={useRead('/api/v1/people/forms', about)}>
      {(forms) =>
        forms.missing.length + forms.signed.length > 0 && (
          <Section title={texts.forms}>
            <List>
              {forms.missing.map((form) => (
                <MissingAt
                  key={form.form_id}
                  studio={studio}
                  person={person}
                  who={name}
                  form={form}
                  may={may}
                />
              ))}
              {forms.signed.map((form) => (
                <SignedAt
                  key={form.form_answer_id}
                  studio={studio}
                  who={name}
                  form={form}
                  may={may}
                  mayRemove={mayRemove}
                />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

function MissingAt({
  studio,
  person,
  who,
  form,
  may,
}: {
  studio: string;
  person: string;
  who: string;
  form: Schemas['MissingForm'];
  may: boolean;
}) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const title = inLanguage(form.title, language, own) ?? '';
  const paper = { person_id: person, form_id: form.form_id, edition: form.edition };
  return (
    <Item
      actions={
        may ? <ScanPaper studio={studio} title={title} who={who} paper={paper} /> : undefined
      }
    >
      {title}
      <Note>{texts.missing}</Note>
    </Item>
  );
}

const noteOf = (
  form: Schemas['SignedForm'],
  messages: ReturnType<typeof useMessages>,
  language: string,
): string => {
  const { deskPage: texts, scanPage: scan } = messages;
  const paper = form.on_paper && (form.pages === 0 ? scan.missing : scan.pages(form.pages));
  return [
    texts.signedOn(momentText(form.signed_at, language)),
    form.on_paper && texts.paper,
    paper,
    !form.counts && texts.over,
  ]
    .filter(Boolean)
    .join(' · ');
};

function SignedAt({
  studio,
  who,
  form,
  may,
  mayRemove,
}: {
  studio: string;
  who: string;
  form: Schemas['SignedForm'];
  may: boolean;
  mayRemove: boolean;
}) {
  const messages = useMessages();
  const language = useLanguage();
  const own = useOwnLanguage();
  const title = inLanguage(form.title, language, own) ?? '';
  const undone = { studio, title, answer: form.form_answer_id };
  return (
    <Item
      actions={
        <>
          <OpenFilled studio={studio} title={title} answer={form.form_answer_id} />
          {may && form.on_paper && (
            <ScanPaper
              studio={studio}
              title={title}
              who={who}
              paper={{ form_answer_id: form.form_answer_id }}
              has={form.pages}
            />
          )}
          {mayRemove &&
            form.on_paper &&
            (form.pages > 0 ? <RemoveScan {...undone} /> : <TakeBack {...undone} />)}
        </>
      }
    >
      {title}
      <Note>{noteOf(form, messages, language)}</Note>
    </Item>
  );
}

interface Undone {
  readonly studio: string;
  readonly title: string;
  readonly answer: string;
}

/** Someone noted it for the wrong client, and there is no scan to remove. */
function TakeBack({ studio, title, answer }: Undone) {
  const texts = useMessages().scanPage;
  return (
    <OpenForm label={texts.takeBack} said={`${texts.takeBack}: ${title}`}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/people/forms/scan/remove"
          submit={texts.takeBack}
          read={() => ({ studio_id: studio, form_answer_id: answer, never_signed: true })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.askAgain}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function RemoveScan({ studio, title, answer }: Undone) {
  const texts = useMessages().scanPage;
  return (
    <OpenForm label={texts.remove} said={`${texts.remove}: ${title}`}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/people/forms/scan/remove"
          submit={texts.remove}
          read={(typed) => ({
            studio_id: studio,
            form_answer_id: answer,
            never_signed: typed.isOn('never_signed'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.forGood}</Note>
          <Tick name="never_signed" label={texts.neverSigned} on={false} />
        </ActForm>
      )}
    </OpenForm>
  );
}
