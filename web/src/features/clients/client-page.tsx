import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { nameOfRecord } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { WithFace } from '../../parts/face.tsx';
import { can, useMe } from '../../parts/me.ts';
import { NotesOf } from '../../parts/notes.tsx';
import { PhotoOf } from '../../parts/photo.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Badge, Page, Row, Section, Tabs } from '../../ui/page.tsx';
import { type About, Contacts, Details, Levels, PersonTags } from './about.tsx';
import { AnswersOf } from './answers-of.tsx';
import { CreditOf } from './credit.tsx';
import { EraseClient } from './erasing.tsx';
import { Family } from './family.tsx';
import { HistoryOf } from './history.tsx';
import { JoinWith, type OnJoined } from './joining.tsx';
import { MembershipsOf } from './memberships.tsx';
import { NewsOf } from './news-of.tsx';
import { NowOf } from './now.tsx';
import { type Part, PARTS } from './part.ts';
import { PassesOf } from './passes.tsx';
import { PurchasesOf } from './purchases.tsx';
import { SignInOf } from './sign-in-of.tsx';
import { BookingsOf, FormsOf, PastVisitsOf } from './visits.tsx';

type Person = Schemas['PersonRecord'];

interface Leaving {
  readonly onJoined: OnJoined;
  readonly onErased: () => void;
}

/** One client: who they are and what is needed at once, and the rest in parts. */
export function ClientPage({
  personId,
  part = PARTS[0],
  ...leaving
}: Leaving & { personId: string; part?: Part | undefined }) {
  const canEdit = can(useMe(), 'people.edit');
  const texts = useMessages().clientsPage;
  const reading = useRead('/api/v1/people/one', { person_id: personId });
  const { outcome } = reading;
  const known = outcome?.type === 'ok' ? outcome.value : undefined;
  return (
    <Page
      title={known === undefined ? '' : nameOfRecord(known)}
      part={texts.parts[part]}
      beside={known !== undefined && <Who person={known} canEdit={canEdit} />}
    >
      <Shown reading={reading}>
        {(person) => (
          <>
            <NowOf person={person.person_id} isHere={!person.archived} />
            <Parts person={personId} open={part} />
            <OnePart part={part} person={person} canEdit={canEdit} {...leaving} />
          </>
        )}
      </Shown>
    </Page>
  );
}

/** What they look like, and how to reach them. */
function Who(about: About) {
  const { person_id, details, photo } = about.person;
  return about.canEdit ? (
    <PhotoOf personId={person_id} name={details} photo={photo} by="desk">
      <Reached {...about} />
    </PhotoOf>
  ) : (
    <WithFace name={details} photo={photo} size="large">
      <Reached {...about} />
    </WithFace>
  );
}

/** How to write to them or call them, or bring them back, without opening anything. */
function Reached({ person: { person_id, archived, is_staff, contacts }, canEdit }: About) {
  const texts = useMessages().clientsPage;
  const main = contacts.filter((contact) => contact.main);
  return (
    (archived || is_staff || main.length > 0) && (
      <Row>
        {is_staff && <Badge>{texts.worksHere}</Badge>}
        {archived && <Badge>{texts.archived}</Badge>}
        {archived && canEdit && (
          <ActButton path="/api/v1/people/restore" input={{ person_id }}>
            {texts.restore}
          </ActButton>
        )}
        {main.map(({ contact_point_id, address }) =>
          address.type === 'email' ? (
            <a
              key={contact_point_id}
              href={`mailto:${encodeURIComponent(address.email).replace('%40', '@')}`}
            >
              {address.email}
            </a>
          ) : (
            <a key={contact_point_id} href={`tel:${address.phone}`}>
              {address.phone}
            </a>
          ),
        )}
      </Row>
    )
  );
}

function Parts({ person, open }: { person: string; open: Part }) {
  const texts = useMessages().clientsPage;
  return (
    <Tabs label={texts.whichPart} open={texts.parts[open]}>
      {PARTS.map((one) => {
        const current = one === open ? 'page' : undefined;
        return (
          <Link
            key={one}
            to="/clients/$person"
            params={{ person }}
            search={{ part: one }}
            aria-current={current}
            activeProps={{ 'aria-current': current }}
          >
            {texts.parts[one]}
          </Link>
        );
      })}
    </Tabs>
  );
}

const SHOWS: Readonly<Record<Part, (about: About & Leaving) => ReactNode>> = {
  visits: Visits,
  purchases: Purchases,
  notes: Notes,
  about: AboutThem,
  account: Account,
};

function OnePart({ part, ...about }: About & Leaving & { part: Part }) {
  const Shows = SHOWS[part];
  return <Shows {...about} />;
}

function Visits({ person: { person_id } }: About) {
  return (
    <>
      <BookingsOf person={person_id} />
      <PastVisitsOf person={person_id} />
    </>
  );
}

function Purchases({ person: { person_id, archived } }: About) {
  return (
    <>
      <MembershipsOf person={person_id} />
      <PassesOf person={person_id} isHere={!archived} />
      <PurchasesOf person={person_id} isHere={!archived} />
      <CreditOf person={person_id} isHere={!archived} />
    </>
  );
}

function Notes({ person: { person_id } }: About) {
  return (
    <>
      <NotesOf person={person_id} />
      <AnswersOf person={person_id} />
    </>
  );
}

function AboutThem(about: About) {
  const { person_id } = about.person;
  return (
    <>
      <Details {...about} />
      <Contacts {...about} />
      <FormsOf person={person_id} name={nameOfRecord(about.person)} />
      <Family {...about} />
      <PersonTags {...about} />
      <Levels {...about} />
      <NewsOf person={person_id} canEdit={about.canEdit} />
    </>
  );
}

function Account({ person, canEdit, onJoined, onErased }: About & Leaving) {
  const { person_id } = person;
  return (
    <>
      {canEdit && <SignInOf person={person_id} worksHere={person.is_staff} />}
      <HistoryOf person={person_id} />
      {canEdit && <JoinWith person={person_id} onJoined={onJoined} />}
      {canEdit && !person.archived && <PutAway person={person} />}
      <EraseClient person={person} onErased={onErased} />
    </>
  );
}

function PutAway({ person: { person_id } }: { person: Person }) {
  const texts = useMessages().clientsPage;
  return (
    <Section title={texts.archive}>
      <ActButton path="/api/v1/people/archive" input={{ person_id }}>
        {texts.archive}
      </ActButton>
    </Section>
  );
}
