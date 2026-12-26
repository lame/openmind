import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { cardText } from '../../parts/cards.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import type { Me } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Item, List, Note, Section } from '../../ui/page.tsx';

type Membership = Schemas['MembershipInfo'];

export function Memberships({ me }: { me: Me }) {
  const texts = useMessages().ownedPage;
  return (
    <Shown reading={useRead('/api/v1/me/memberships')}>
      {({ items }) =>
        items.length === 0 ? null : (
          <Section title={texts.memberships}>
            <List>
              {items.map((one) => (
                <OneMembership
                  key={one.membership_id}
                  membership={one}
                  isPayer={one.payer_id === me.person_id}
                />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

/** When it goes on or ends, and with which card. */
function useWhen(membership: Membership, isPayer: boolean): string {
  const { state, end_on, next_bill_on, card, is_on_hold } = membership;
  const texts = useMessages().ownedPage;
  const language = useLanguage();
  const goesOn = state === 'active' || state === 'frozen';
  const bill = is_on_hold
    ? texts.onHold
    : goesOn && end_on == null
      ? texts.nextBill(dateText(next_bill_on, language))
      : '';
  const facts = [
    texts.states[state],
    end_on == null ? '' : texts.endsOn(dateText(end_on, language)),
    isPayer ? bill : '',
    goesOn && card != null ? texts.paysWith(cardText(card)) : '',
  ];
  return facts.filter((fact) => fact !== '').join(' · ');
}

function OneMembership({ membership, isPayer }: { membership: Membership; isPayer: boolean }) {
  const texts = useMessages().ownedPage;
  const own = useOwnLanguage();
  const name = inLanguage(membership.name, useLanguage(), own) ?? '';
  const when = useWhen(membership, isPayer);
  const { membership_id, state } = membership;
  const input = { membership_id };
  return (
    <Item
      actions={
        <>
          {isPayer && (state === 'active' || state === 'frozen') && (
            <ActButton path="/api/v1/me/memberships/end" input={input} said={texts.leaveThis(name)}>
              {texts.leave}
            </ActButton>
          )}
          {isPayer && state === 'ending' && (
            <ActButton path="/api/v1/me/memberships/keep" input={input}>
              {texts.keep}
            </ActButton>
          )}
        </>
      }
    >
      {name}
      <Note>{when}</Note>
      {membership.owed.map((owed) => (
        <Owed
          key={owed.order_id}
          owed={owed}
          // The money may have come after all. Nobody should pay it again before someone looked.
          waits={membership.is_on_hold && owed.next_try_at == null}
        />
      ))}
    </Item>
  );
}

/** What the bank said. What never came to it is no news for the person. */
const why = (failure: string | null | undefined, texts: Readonly<Record<string, string>>): string =>
  texts[failure ?? ''] ?? '';

function Owed({ owed, waits }: { owed: Schemas['OwedPeriod']; waits: boolean }) {
  const texts = useMessages().ownedPage;
  const language = useLanguage();
  const { leave } = usePlatform();
  const next = owed.next_try_at;
  const said = [
    texts.owed(moneyText(owed.total, owed.currency, language), dateText(owed.from, language)),
    why(owed.failure, texts.failures),
    next == null ? '' : texts.nextTry(momentText(next, language)),
  ];
  return (
    <>
      <Alert>{said.filter((one) => one !== '').join(' ')}</Alert>
      {!waits && (
        <ActButton
          path="/api/v1/me/memberships/pay"
          input={{ order_id: owed.order_id }}
          onDone={() => {
            leave(`/pay/${owed.order_id}`);
          }}
        >
          {texts.payNow}
        </ActButton>
      )}
    </>
  );
}

export function Passes() {
  const texts = useMessages().ownedPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return (
    <Shown reading={useRead('/api/v1/me/passes')}>
      {({ items }) => {
        const usable = items.filter(({ state }) => state === 'active' || state === 'paused');
        return usable.length === 0 ? null : (
          <Section title={texts.passes}>
            <List>
              {usable.map(({ pass_id, name, state, left, until }) => (
                <Item key={pass_id}>
                  {inLanguage(name, language, own)}
                  <Note>
                    {[
                      left == null ? texts.unlimited : texts.left(left),
                      until == null ? '' : texts.usableUntil(dateText(until, language)),
                      state === 'paused' ? texts.paused : '',
                    ]
                      .filter((fact) => fact !== '')
                      .join(' · ')}
                  </Note>
                </Item>
              ))}
            </List>
          </Section>
        );
      }}
    </Shown>
  );
}
