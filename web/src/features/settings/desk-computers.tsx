import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Badge, Item, List, Note, Onward, Section } from '../../ui/page.tsx';

type Computer = Schemas['DeskComputerInfo'];

const MINUTES = [5, 15, 30, 60];
const USUAL = 15;

/** The computers that a studio keeps ready at its front desk. */
export function DeskComputers() {
  const texts = useMessages().deskComputersPage;
  const [studio, setStudio] = useState<string>();
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Note>{texts.pins}</Note>
      <Onward>
        <Link to="/account">{texts.toPin}</Link>
      </Onward>
      <OpenStudio chosen={studio} may={['team.edit']} onPick={setStudio}>
        {({ studio_id }) => <OfStudio key={studio_id} studioId={studio_id} />}
      </OpenStudio>
    </Section>
  );
}

function OfStudio({ studioId }: { studioId: string }) {
  const texts = useMessages().deskComputersPage;
  return (
    <Shown reading={useRead('/api/v1/auth/desk/computers', { studio_id: studioId })}>
      {({ items }) => (
        <>
          {items.length === 0 ? (
            <p>{texts.none}</p>
          ) : (
            <List>
              {items.map((one) => (
                <One key={one.desk_computer_id} computer={one} studioId={studioId} />
              ))}
            </List>
          )}
          {!items.some(({ current }) => current) && <Add studioId={studioId} />}
        </>
      )}
    </Shown>
  );
}

const readComputer = (typed: Typed) => ({
  name: typed.text('name'),
  lock_minutes: typed.number('lock_minutes'),
});

function Fields({ name, minutes }: { name: string; minutes: number }) {
  const texts = useMessages().deskComputersPage;
  const all = [...new Set([...MINUTES, minutes])].sort((a, b) => a - b);
  return (
    <>
      <TextField name="name" required label={texts.name} value={name} />
      <SelectField
        name="lock_minutes"
        label={texts.lockAfter}
        value={String(minutes)}
        choices={all.map((one) => [String(one), texts.minutes(one)])}
      />
    </>
  );
}

function Add({ studioId }: { studioId: string }) {
  const texts = useMessages().deskComputersPage;
  return (
    <OpenForm label={texts.add}>
      {(close, cancel) => (
        <>
          <p>{texts.addWhy}</p>
          <ActForm
            path="/api/v1/auth/desk/computers/register"
            submit={texts.add}
            needs={() => ['name']}
            read={(typed) => ({ studio_id: studioId, ...readComputer(typed) })}
            onDone={close}
            more={cancel}
          >
            <Fields name={texts.firstName} minutes={USUAL} />
          </ActForm>
        </>
      )}
    </OpenForm>
  );
}

function One({ computer, studioId }: { computer: Computer; studioId: string }) {
  const messages = useMessages();
  const texts = messages.deskComputersPage;
  const language = useLanguage();
  const { desk_computer_id, name, lock_minutes, used_at, shut, at_it, current } = computer;
  const which = { studio_id: studioId, desk_computer_id };
  const change = messages.settingsPage.change;
  return (
    <Item
      actions={
        <>
          {shut && (
            <ActButton
              path="/api/v1/auth/desk/computers/open"
              input={which}
              said={`${texts.openAgain}: ${name}`}
            >
              {texts.openAgain}
            </ActButton>
          )}
          <OpenForm label={change} said={`${change}: ${name}`} title={name}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/auth/desk/computers/change"
                needs={() => ['name']}
                read={(typed) => ({ ...which, ...readComputer(typed) })}
                onDone={close}
                more={cancel}
              >
                <Fields name={name} minutes={lock_minutes} />
              </ActForm>
            )}
          </OpenForm>
          <OpenForm label={texts.end} said={`${texts.end}: ${name}`} title={texts.endTitle(name)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/auth/desk/computers/end"
                submit={texts.end}
                read={() => which}
                onDone={close}
                more={cancel}
              >
                <p>{texts.endWhy}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      {name} {current && <Badge>{texts.here}</Badge>}{' '}
      {shut && <Badge look="bad">{texts.isShut}</Badge>}
      <Note>{texts.locksAfter(lock_minutes)}</Note>
      <Note>
        {at_it == null ? texts.lastUsed(momentText(used_at, language)) : texts.whoNow(at_it)}
      </Note>
    </Item>
  );
}
