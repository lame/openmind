import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { PersonPicker } from '../../parts/person-picker.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Page, Section } from '../../ui/page.tsx';

type Roles = Schemas['Roles'];
type Member = Schemas['TeamMember'];
type RoleChoice = Schemas['RoleChoice'];

/** The list to choose from holds the name of a role that all have, or the id of an own one. */
function readRole(text: string, roles: Roles): RoleChoice {
  const named = roles.named.find(({ role }) => role === text);
  return named === undefined
    ? { type: 'custom', custom_role_id: text }
    : { type: 'named', role: named.role };
}

/** Who works here, and what each may do. */
export function TeamPage() {
  return (
    <Page title={useMessages().settingsPage.team}>
      <Team />
    </Page>
  );
}

function Team() {
  const texts = useMessages().settingsPage;
  const me = useMe();
  const team = useRead('/api/v1/team');
  return (
    <Shown reading={useRead('/api/v1/roles')}>
      {(roles) => (
        <>
          <Section title={texts.team}>
            <Shown reading={team}>{({ items }) => <Members members={items} />}</Shown>
            <OpenForm label={texts.giveRole}>
              {(close, cancel) => (
                <Shown reading={team}>
                  {({ items }) => (
                    <GiveRole roles={roles} members={items} onDone={close} cancel={cancel} />
                  )}
                </Shown>
              )}
            </OpenForm>
          </Section>
          <Section title={texts.ownRoles}>
            <OwnRoles roles={roles} />
          </Section>
          {can(me, 'offer.edit') && (
            <Section title={texts.instructors}>
              <Shown reading={team}>{({ items }) => <InstructorTexts members={items} />}</Shown>
            </Section>
          )}
        </>
      )}
    </Shown>
  );
}

function useStudioNames(): (id: string | null | undefined) => string {
  const texts = useMessages().settingsPage;
  const studios = useStudios();
  return (id) =>
    id == null
      ? texts.everywhere
      : (studios.find(({ studio_id }) => studio_id === id)?.name ?? '…');
}

function useStudios(): readonly Schemas['StudioInfo'][] {
  const { outcome } = useRead('/api/v1/places');
  return outcome?.type === 'ok' ? outcome.value.items.map(({ studio }) => studio) : [];
}

function Members({ members }: { members: readonly Member[] }) {
  const texts = useMessages().settingsPage;
  const where = useStudioNames();
  return (
    <List>
      {members.flatMap((member) =>
        member.roles.map(({ role_grant_id, held }) => (
          <Item
            key={role_grant_id}
            actions={
              <ActButton path="/api/v1/team/take-role" input={{ role_grant_id }}>
                {texts.takeAway}
              </ActButton>
            }
          >
            {fullName(member)}
            <Note>
              {held.role.type === 'named' ? texts.roles[held.role.role] : held.custom_name} ·{' '}
              {where(held.studio_id)}
            </Note>
          </Item>
        )),
      )}
    </List>
  );
}

function GiveRole({
  roles,
  members,
  onDone,
  cancel,
}: {
  roles: Roles;
  members: readonly Member[];
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().settingsPage;
  const studios = useStudios();
  const [person, setPerson] = useState<Schemas['PersonLine']>();
  const [role, setRole] = useState('instructor');
  if (person === undefined) {
    return (
      <>
        <PersonPicker
          label={texts.findPerson}
          onPick={setPerson}
          ifNobody={
            <p>
              {texts.addFirst} <Link to="/clients">{texts.toClients}</Link>
            </p>
          }
        />
        {cancel}
      </>
    );
  }
  const held = members.find(({ person_id }) => person_id === person.person_id)?.roles ?? [];
  const isOwner = held.some(({ held: { role } }) => role.type === 'named' && role.role === 'owner');
  const takesEmail = held.length === 0 || (role === 'owner' && !isOwner);
  return (
    <ActForm
      path="/api/v1/team/give-role"
      read={(typed) => ({
        person_id: person.person_id,
        role: readRole(typed.text('role'), roles),
        studio_id: typed.maybe('studio_id'),
        email: takesEmail ? typed.text('email') : null,
      })}
      submit={texts.giveRole}
      onDone={onDone}
      more={cancel}
    >
      <p>{fullName(person)}</p>
      <SelectField
        name="role"
        label={texts.role}
        value={role}
        onPick={setRole}
        choices={[
          ...roles.named.map(({ role }) => [role, texts.roles[role]] as const),
          ...roles.custom.map(({ custom_role_id, name }) => [custom_role_id, name] as const),
        ]}
      />
      {takesEmail && (
        <TextField
          name="email"
          type="email"
          required
          label={texts.workEmail}
          hint={texts.workEmailHint}
        />
      )}
      <SelectField
        name="studio_id"
        label={texts.where}
        value=""
        choices={[
          ['', texts.everywhere],
          ...studios.map(({ studio_id, name }) => [studio_id, name] as const),
        ]}
      />
    </ActForm>
  );
}

function RoleFields({ roles, now }: { roles: Roles; now?: Schemas['CustomRoleInfo'] }) {
  const texts = useMessages().settingsPage;
  return (
    <>
      <TextField name="name" required label={texts.name} value={now?.name} />
      <ChoicesField
        name="permissions"
        kind="any"
        label={texts.may}
        chosen={now?.permissions ?? []}
        choices={roles.can_pick.map((one) => [one, texts.permissions[one]])}
      />
    </>
  );
}

function OwnRoles({ roles }: { roles: Roles }) {
  const messages = useMessages();
  const texts = messages.settingsPage;
  const read = (typed: Typed) => ({
    name: typed.text('name'),
    permissions: roles.can_pick.filter((one) => typed.all('permissions').includes(one)),
  });
  return (
    <>
      <List>
        {roles.custom.map((one) => (
          <Item
            key={one.custom_role_id}
            actions={
              <>
                <OpenForm label={texts.change} title={one.name}>
                  {(close, cancel) => (
                    <ActForm
                      path="/api/v1/roles/change"
                      version={one.version}
                      read={(typed, opened) => ({
                        custom_role_id: one.custom_role_id,
                        version: opened,
                        ...read(typed),
                      })}
                      onDone={close}
                      more={cancel}
                    >
                      <RoleFields roles={roles} now={one} />
                    </ActForm>
                  )}
                </OpenForm>
                <ActButton
                  path="/api/v1/roles/archive"
                  input={{ custom_role_id: one.custom_role_id }}
                >
                  {messages.remove}
                </ActButton>
              </>
            }
          >
            {one.name}
            <Note>{one.permissions.map((may) => texts.permissions[may]).join(', ')}</Note>
          </Item>
        ))}
      </List>
      <OpenForm label={texts.addRole}>
        {(close, cancel) => (
          <ActForm path="/api/v1/roles/create" read={read} onDone={close} more={cancel}>
            <RoleFields roles={roles} />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}

/** What clients read about each of the team, in the reader's language and the company's own. */
function InstructorTexts({ members }: { members: readonly Member[] }) {
  const texts = useMessages().settingsPage;
  const studios = useStudios();
  const [first] = studios;
  return (
    <List>
      {members.map((member) => {
        const studio = member.roles.find(({ held }) => held.studio_id != null)?.held.studio_id;
        const at = studio ?? first?.studio_id;
        return (
          <Item
            key={member.person_id}
            actions={
              at !== undefined && (
                <OpenForm label={texts.change} title={fullName(member)}>
                  {(close, cancel) => (
                    <InstructorForm member={member} studio={at} onDone={close} cancel={cancel} />
                  )}
                </OpenForm>
              )
            }
          >
            {fullName(member)}
          </Item>
        );
      })}
    </List>
  );
}

function InstructorForm({
  member,
  studio,
  onDone,
  cancel,
}: {
  member: Member;
  studio: string;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().settingsPage;
  const own = useOwnLanguage();
  const language = useLanguage();
  const languages = own.startsWith(language) ? [own] : [own, language];
  const { person_id } = member;
  return (
    <Shown reading={useRead('/api/v1/instructors/staff', { studio_id: studio })}>
      {({ items }) => {
        const now = items.find((one) => one.person_id === person_id);
        return (
          <ActForm
            path="/api/v1/instructors/set"
            read={(typed) => ({
              person_id,
              position: now?.position ?? 0,
              published: typed.isOn('published'),
              copy: {
                ...now?.copy,
                ...Object.fromEntries(
                  languages.map((tag) => [
                    tag,
                    {
                      name: typed.text('copy.name'),
                      summary: typed.text(`${tag === own ? 'copy' : tag}.summary`),
                      description: typed.text(`${tag === own ? 'copy' : tag}.description`),
                    },
                  ]),
                ),
              },
            })}
            onDone={onDone}
            more={cancel}
          >
            <TextField
              name="copy.name"
              required
              label={texts.publicName}
              value={now?.copy?.[own]?.name ?? member.given_name}
            />
            {languages.map((tag) => (
              <InstructorCopy
                key={tag}
                tag={tag}
                now={now?.copy?.[tag]}
                own={own}
                isOne={languages.length === 1}
              />
            ))}
            <Tick name="published" label={texts.showInstructor} on={now?.published ?? false} />
          </ActForm>
        );
      }}
    </Shown>
  );
}

function InstructorCopy({
  tag,
  now,
  own,
  isOne,
}: {
  tag: string;
  own: string;
  now: Schemas['InstructorCopy'] | undefined;
  isOne: boolean;
}) {
  const texts = useMessages().settingsPage;
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  const more = isOne ? '' : ` · ${names.of(tag) ?? tag}`;
  return (
    <>
      <TextField
        name={`${tag === own ? 'copy' : tag}.summary`}
        label={`${texts.summary}${more}`}
        value={now?.summary}
      />
      <LongTextField
        name={`${tag === own ? 'copy' : tag}.description`}
        label={`${texts.description}${more}`}
        value={now?.description ?? ''}
      />
    </>
  );
}
