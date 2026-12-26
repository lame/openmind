import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { cardText } from '../../parts/cards.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Membership = Schemas['MembershipInfo'];

/** What a client is a member of or pays for. */
export function MembershipsOf({ person }: { person: string }) {
  const texts = useMessages().heldPage;
  const mayChange = can(useMe(), 'passes.adjust');
  return (
    <Shown isQuiet reading={useRead('/api/v1/people/memberships', { person_id: person })}>
      {({ items }) =>
        items.length > 0 && (
          <Section title={texts.memberships}>
            <List>
              {items.map((one) => (
                <OneMembership
                  key={one.membership_id}
                  membership={one}
                  person={person}
                  mayChange={mayChange}
                />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

/** What it is, in short facts. What costs money is only there for who may see it. */
function useFacts(membership: Membership, person: string): string[] {
  const messages = useMessages();
  const texts = messages.heldPage;
  const language = useLanguage();
  const day = (text: string) => dateText(text, language);
  const { state, started_on, next_bill_on, committed_until, end_on, freeze, payer_id } = membership;
  const goesOn = state === 'active' || state === 'frozen';
  return [
    messages.ownedPage.states[state],
    texts.since(day(started_on)),
    goesOn ? texts.nextBill(day(next_bill_on)) : '',
    committed_until == null ? '' : texts.agreedUntil(day(committed_until)),
    end_on == null ? '' : texts.endsOn(day(end_on)),
    freeze == null ? '' : texts.breakDays(day(freeze.from), day(freeze.until)),
    payer_id === person ? '' : texts.paidByOther,
  ].filter((fact) => fact !== '');
}

function OneMembership({
  membership,
  person,
  mayChange,
}: {
  membership: Membership;
  person: string;
  mayChange: boolean;
}) {
  const texts = useMessages().heldPage;
  const name = inLanguage(membership.name, useLanguage(), useOwnLanguage()) ?? '';
  const facts = useFacts(membership, person);
  const { membership_id, is_on_hold, card } = membership;
  return (
    <Item
      actions={
        mayChange && membership.state !== 'ended' && <Changes membership={membership} name={name} />
      }
    >
      {name}
      <Note>{facts.join(' · ')}</Note>
      {card != null && <Note>{texts.paidWith(cardText(card))}</Note>}
      {is_on_hold && (
        <>
          <Alert>{texts.onHold}</Alert>
          {mayChange && (
            <ActButton path="/api/v1/memberships/resume-billing" input={{ membership_id }}>
              {texts.goOn}
            </ActButton>
          )}
        </>
      )}
      {membership.owed.map((owed) => (
        <Owed key={owed.order_id} owed={owed} mayLetGo={mayChange} />
      ))}
    </Item>
  );
}

function Owed({ owed, mayLetGo }: { owed: Schemas['OwedPeriod']; mayLetGo: boolean }) {
  const texts = useMessages().heldPage;
  const language = useLanguage();
  const { order_id, total, currency, from, next_try_at } = owed;
  const price = moneyText(total, currency, language);
  return (
    <>
      <Alert>
        {[
          texts.owed(price, dateText(from, language)),
          ...(next_try_at == null ? [] : [texts.nextTry(momentText(next_try_at, language))]),
        ].join(' ')}
      </Alert>
      <Row>
        <Link to="/sales/$order" params={{ order: order_id }}>
          {texts.takeMoney}
        </Link>
        {mayLetGo && (
          <OpenForm label={texts.letGo} said={texts.letGoOf(price)} title={texts.letGoOf(price)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/memberships/waive"
                submit={texts.letGo}
                read={() => ({ order_id })}
                onDone={close}
                more={cancel}
              >
                <Note>{texts.letGoWhy}</Note>
              </ActForm>
            )}
          </OpenForm>
        )}
      </Row>
    </>
  );
}

function Changes({ membership, name }: { membership: Membership; name: string }) {
  const texts = useMessages().heldPage;
  const { membership_id, state, freeze } = membership;
  const input = { membership_id };
  return (
    <>
      {state === 'active' && freeze == null && <GiveBreak membership={membership} />}
      {freeze != null && (
        <ActButton path="/api/v1/memberships/unfreeze" input={input}>
          {texts.endBreak}
        </ActButton>
      )}
      {state === 'ending' && (
        <ActButton path="/api/v1/memberships/keep" input={input}>
          {texts.keep}
        </ActButton>
      )}
      <EndIt membership={membership} name={name} />
    </>
  );
}

function GiveBreak({ membership }: { membership: Membership }) {
  const texts = useMessages().heldPage;
  const { membership_id } = membership;
  return (
    <OpenForm label={texts.giveBreak}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/memberships/freeze"
          submit={texts.giveBreak}
          needs={() => ['from', 'until']}
          read={(typed) => ({
            membership_id,
            from: typed.text('from'),
            until: typed.text('until'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.breakWhy}</Note>
          <TextField name="from" type="date" label={texts.from} />
          <TextField name="until" type="date" label={texts.until} />
        </ActForm>
      )}
    </OpenForm>
  );
}

type When = Schemas['LeaveWhen'];

/** When it can end. Without a paid day left, that is only today, and one that ends already can only
 * end sooner. */
function whensOf({ state, end_on, next_bill_on }: Membership): readonly [When, ...When[]] {
  if (state === 'past_due') {
    return ['today'];
  }
  if (state !== 'ending') {
    return ['as_agreed', 'paid_days_over', 'today'];
  }
  return end_on != null && end_on > next_bill_on ? ['paid_days_over', 'today'] : ['today'];
}

function EndIt({ membership, name }: { membership: Membership; name: string }) {
  const texts = useMessages().heldPage;
  const { membership_id, owed, state } = membership;
  const whens = whensOf(membership);
  const [first] = whens;
  return (
    <OpenForm label={texts.end} said={texts.endOf(name)} title={texts.endOf(name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/memberships/end"
          submit={texts.end}
          read={(typed) => ({
            membership_id,
            when: whens.find((one) => one === typed.text('when')) ?? first,
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.endWhy}</Note>
          {owed.length > 0 && (
            <Alert>{state === 'past_due' ? texts.owedGoes : texts.owedGoesToday}</Alert>
          )}
          <ChoicesField
            name="when"
            label={texts.when}
            kind="one"
            chosen={[first]}
            choices={whens.map((one) => [one, texts.whens[one]])}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
