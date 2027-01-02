import type { ReactNode } from 'react';
import { type Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { NotesOf } from '../../parts/notes.tsx';
import { PhotoOf } from '../../parts/photo.tsx';
import { Face } from '../../parts/face.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useTags } from '../../parts/tags.ts';
import { Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';
import { AnswersOf } from './answers-of.tsx';
import { CreditOf } from './credit.tsx';
import { MembershipsOf } from './memberships.tsx';
import { NewsOf } from './news-of.tsx';
import { PassesOf } from './passes.tsx';
import { PurchasesOf } from './purchases.tsx';
import { DetailFields, readDetails, useBornLater } from './details.tsx';
import { HistoryOf } from './history.tsx';
import { Family } from './family.tsx';
import { EraseClient } from './erasing.tsx';
import { JoinWith, type OnJoined } from './joining.tsx';
import { SignInOf } from './sign-in-of.tsx';
import { BookingsOf, FormsOf, PastVisitsOf } from './visits.tsx';

type Person = Schemas['PersonRecord'];
export interface About {
  readonly person: Person;
  readonly canEdit: boolean;
}

export function ClientPage({
  personId,
  onJoined,
  onErased,
}: {
  personId: string;
  onJoined: OnJoined;
  onErased: () => void;
}) {
  const canEdit = can(useMe(), 'people.edit');
  const reading = useRead('/api/v1/people/one', { person_id: personId });
  const { outcome } = reading;
  const title = outcome?.type === 'ok' ? fullName(outcome.value.details) : '';
  return (
    <Page title={title}>
      <Shown reading={reading}>
        {(person) => (
          <>
            <Details person={person} canEdit={canEdit} />
            <Contacts person={person} canEdit={canEdit} />
            {canEdit && <SignInOf person={person.person_id} />}
            <NotesOf person={person.person_id} />
            <NewsOf person={person.person_id} canEdit={canEdit} />
            <AnswersOf person={person.person_id} />
            <BookingsOf person={person.person_id} />
            <PastVisitsOf person={person.person_id} />
            <MembershipsOf person={person.person_id} />
            <PassesOf person={person.person_id} isHere={!person.archived} />
            <PurchasesOf person={person.person_id} isHere={!person.archived} />
            <CreditOf person={person.person_id} isHere={!person.archived} />
            <FormsOf person={person.person_id} />
            <Family person={person} canEdit={canEdit} />
            <PersonTags person={person} canEdit={canEdit} />
            <Levels person={person} canEdit={canEdit} />
            <HistoryOf person={person.person_id} />
            {canEdit && <JoinWith person={person.person_id} onJoined={onJoined} />}
            {canEdit && <PutAway person={person} />}
            <EraseClient person={person} onErased={onErased} />
          </>
        )}
      </Shown>
    </Page>
  );
}

function Details({ person, canEdit }: About) {
  const bornLater = useBornLater();
  const messages = useMessages();
  const texts = messages.clientsPage;
  const { details, person_id, version } = person;
  const language = useLanguage();
  const facts = [
    person.archived ? texts.archived : '',
    details.pronouns,
    details.born_on == null ? '' : dateText(details.born_on, language),
    details.language ?? '',
  ].filter((fact) => fact !== '');
  return (
    <>
      {canEdit ? (
        <PhotoOf personId={person_id} name={details} photo={person.photo} by="desk" />
      ) : (
        person.photo != null && <Face name={details} photo={person.photo} size="large" />
      )}
      {facts.length > 0 && <p>{facts.join(' · ')}</p>}
      {canEdit && (
        <OpenForm label={messages.settingsPage.change} title={texts.details}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/people/change"
              version={version}
              read={(typed, opened) => ({
                person_id,
                version: opened,
                details: readDetails(typed),
              })}
              check={bornLater}
              onDone={close}
              more={cancel}
            >
              <DetailFields now={details} />
            </ActForm>
          )}
        </OpenForm>
      )}
    </>
  );
}

function Contacts({ person, canEdit }: About) {
  const texts = useMessages().clientsPage;
  const isManager = can(useMe(), 'passes.adjust');
  const isLockedOut =
    person.guardians.length === 0 && person.contacts.every(({ signs_in }) => !signs_in);
  const { person_id } = person;
  return (
    <Section title={texts.contacts}>
      {person.is_staff && <Note>{texts.staffOnly}</Note>}
      <List>
        {person.contacts.map((contact) => (
          <OneContact
            key={contact.contact_point_id}
            personId={person_id}
            contact={contact}
            canEdit={canEdit}
            isManager={isManager}
          >
            {isManager && isLockedOut && contact.kept_closed && (
              <LetIn input={{ person_id, contact_point_id: contact.contact_point_id }} />
            )}
          </OneContact>
        ))}
      </List>
      {isManager && !isLockedOut && person.contacts.some((one) => one.kept_closed) && (
        <Note>{texts.lostOld}</Note>
      )}
      {canEdit && (
        <Row>
          <OpenForm label={texts.addEmail}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/people/contacts/add"
                read={(typed) => ({
                  person_id,
                  address: { type: 'email', email: typed.text('address') },
                })}
                onDone={close}
                more={cancel}
              >
                <TextField name="address" type="email" label={texts.email} />
              </ActForm>
            )}
          </OpenForm>
          <OpenForm label={texts.addPhone}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/people/contacts/add"
                read={(typed) => ({
                  person_id,
                  address: { type: 'phone', phone: typed.text('address') },
                })}
                onDone={close}
                more={cancel}
              >
                <TextField name="address" type="tel" label={texts.phone} hint={texts.phoneHint} />
              </ActForm>
            )}
          </OpenForm>
        </Row>
      )}
    </Section>
  );
}

/** For someone whose old email is lost. Whoever still has one that works confirms the new one. */
function LetIn({ input }: { input: Schemas['LetClientIn'] }) {
  const texts = useMessages().clientsPage;
  return (
    <OpenForm label={texts.letIn}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/people/contacts/let-in"
          submit={texts.letInNow}
          read={() => input}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.letInWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function OneContact({
  personId,
  contact,
  canEdit,
  isManager,
  children,
}: {
  personId: string;
  contact: Schemas['Contact'];
  canEdit: boolean;
  isManager: boolean;
  children: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.clientsPage;
  const { address, main, signs_in, kept_closed, contact_point_id } = contact;
  const input = { person_id: personId, contact_point_id };
  // Only a manager takes away what opens the account.
  const maySayWhoGetsIn = isManager || !signs_in;
  const facts = [main ? texts.main : '', signs_in ? texts.signsIn : ''].filter(Boolean);
  return (
    <Item
      actions={
        canEdit && (
          <>
            {!main && (
              <ActButton path="/api/v1/people/contacts/make-main" input={input}>
                {texts.makeMain}
              </ActButton>
            )}
            {maySayWhoGetsIn && (
              <ActButton path="/api/v1/people/contacts/remove" input={input}>
                {messages.remove}
              </ActButton>
            )}
            {children}
          </>
        )
      }
    >
      {address.type === 'email' ? address.email : address.phone}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
      {kept_closed && <Note>{texts.keptClosed}</Note>}
    </Item>
  );
}

function PersonTags({ person, canEdit }: About) {
  const texts = useMessages().clientsPage;
  const tags = useTags();
  const { person_id, tag_ids } = person;
  const own = tags.filter(({ tag_id }) => tag_ids.includes(tag_id));
  const others = tags.filter(({ tag_id }) => !tag_ids.includes(tag_id));
  const [first] = others;
  return (
    <Section title={texts.tags}>
      <List>
        {own.map(({ tag_id, name }) => (
          <Item
            key={tag_id}
            actions={
              canEdit && (
                <ActButton path="/api/v1/people/tags/remove" input={{ person_id, tag_id }}>
                  {texts.takeTag(name)}
                </ActButton>
              )
            }
          >
            {name}
          </Item>
        ))}
      </List>
      {tags.length === 0 && <Note>{texts.noTags}</Note>}
      {canEdit && first !== undefined && (
        <OpenForm label={texts.addTag}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/people/tags/add"
              read={(typed) => ({ person_id, tag_id: typed.text('tag_id') })}
              onDone={close}
              more={cancel}
            >
              <SelectField
                name="tag_id"
                label={texts.tags}
                value={first.tag_id}
                choices={others.map(({ tag_id, name }) => [tag_id, name])}
              />
            </ActForm>
          )}
        </OpenForm>
      )}
    </Section>
  );
}

function Levels({ person, canEdit }: About) {
  const texts = useMessages().clientsPage;
  const language = useLanguage();
  const { outcome } = useRead('/api/v1/client-levels');
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  const [first] = all;
  const { person_id } = person;
  return first === undefined ? null : (
    <Section title={texts.levels}>
      <List>
        {person.levels.map(({ person_level_id, name, last_day }) => (
          <Item
            key={person_level_id}
            actions={
              canEdit && (
                <ActButton path="/api/v1/client-levels/end" input={{ person_level_id }}>
                  {texts.endLevel}
                </ActButton>
              )
            }
          >
            {name} {last_day != null && texts.levelUntil(dateText(last_day, language))}
          </Item>
        ))}
      </List>
      {canEdit && (
        <OpenForm label={texts.giveLevel}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/client-levels/give"
              read={(typed) => ({
                person_id,
                client_level_id: typed.text('client_level_id'),
                last_day: typed.maybe('last_day'),
              })}
              onDone={close}
              more={cancel}
            >
              <SelectField
                name="client_level_id"
                label={texts.level}
                value={first.client_level_id}
                choices={all.map(({ client_level_id, name }) => [client_level_id, name])}
              />
              <TextField
                name="last_day"
                type="date"
                label={texts.lastDay}
                hint={texts.lastDayHint}
              />
            </ActForm>
          )}
        </OpenForm>
      )}
    </Section>
  );
}

function PutAway({ person }: { person: Person }) {
  const texts = useMessages().clientsPage;
  const { person_id } = person;
  return (
    <Section title={person.archived ? texts.archived : texts.archive}>
      {person.archived ? (
        <ActButton path="/api/v1/people/restore" input={{ person_id }}>
          {texts.restore}
        </ActButton>
      ) : (
        <ActButton path="/api/v1/people/archive" input={{ person_id }}>
          {texts.archive}
        </ActButton>
      )}
    </Section>
  );
}
