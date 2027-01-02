import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { can, useMe } from '../../parts/me.ts';
import { useLineName } from '../../parts/order-lines.tsx';
import { OneOf } from '../../parts/own-studios.tsx';
import { PersonNow } from '../../parts/person-now.tsx';
import { SEES_SALES } from '../../parts/rights.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note } from '../../ui/page.tsx';

type Bill = Schemas['OrderInfo'];

/** The others are behind a button. */
const MOST_BILLS = 3;

/**
 * What is asked about them first, each with what can be done about it: what they owe, in every
 * studio, and for whoever works the desk what they come with and what they have booked there.
 */
export function NowOf({ person, isHere }: { person: string; isHere: boolean }) {
  const texts = useMessages().clientsPage;
  const me = useMe();
  return (
    <section aria-label={texts.now}>
      {SEES_SALES.some((one) => can(me, one)) && <Owes person={person} />}
      {isHere && can(me, 'bookings.edit') && <AtTheDesk person={person} />}
    </section>
  );
}

const usePlaces = () => {
  const { outcome } = useRead('/api/v1/places');
  return outcome?.type === 'ok' ? outcome.value.items : [];
};

function AtTheDesk({ person }: { person: string }) {
  const me = useMe();
  const [chosen, setChosen] = useState<string>();
  const studios = usePlaces()
    .filter(({ state }) => state !== 'closed')
    .map(({ studio }) => studio)
    .filter(({ studio_id }) =>
      (['bookings.edit', 'people.view'] as const).every((one) => can(me, one, studio_id)),
    );
  return (
    <OneOf studios={studios} chosen={chosen} onPick={setChosen}>
      {(studio) => <PersonNow isShort key={studio.studio_id} studio={studio} person={person} />}
    </OneOf>
  );
}

function Owes({ person }: { person: string }) {
  const texts = useMessages().clientsPage;
  const [isAll, setIsAll] = useState(false);
  return (
    <Shown isQuiet reading={useRead('/api/v1/people/orders', { person_id: person, unpaid: true })}>
      {({ items }) => {
        const shown = isAll ? items : items.slice(0, MOST_BILLS);
        return (
          items.length > 0 && (
            <List>
              {shown.map((bill) => (
                <OneBill key={bill.order_id} bill={bill} person={person} />
              ))}
              {items.length > shown.length && (
                <Item>
                  <Button
                    quiet
                    onPress={() => {
                      setIsAll(true);
                    }}
                  >
                    {texts.moreUnpaid(items.length - shown.length)}
                  </Button>
                </Item>
              )}
            </List>
          )
        );
      }}
    </Shown>
  );
}

/** What it is for, and who pays it when that is someone else. */
function useFacts(person: string): (bill: Bill) => string {
  const { salesPage } = useMessages();
  const language = useLanguage();
  const nameOf = useLineName();
  const places = usePlaces();
  return ({
    lines,
    session_at,
    created_at,
    time_zone,
    studio_id,
    buyer_id,
    buyer_name,
    pay_by,
  }) => {
    const studio = places.find((one) => one.studio.studio_id === studio_id)?.studio.name;
    return [
      lines.map(nameOf).join(', '),
      momentText(session_at ?? created_at, language, time_zone),
      places.length > 1 && studio,
      buyer_id !== person && buyer_name,
      pay_by != null && salesPage.payBy(dateText(pay_by, language)),
    ]
      .filter(Boolean)
      .join(' · ');
  };
}

function OneBill({ bill, person }: { bill: Bill; person: string }) {
  const { clientsPage, heldPage } = useMessages();
  const language = useLanguage();
  const facts = useFacts(person)(bill);
  const { order_id, total, currency } = bill;
  return (
    <Item
      actions={
        <Link
          to="/sales/$order"
          params={{ order: order_id }}
          aria-label={`${heldPage.takeMoney}: ${facts}`}
        >
          {heldPage.takeMoney}
        </Link>
      }
    >
      <Note urgent>{clientsPage.owes(moneyText(total, currency, language))}</Note>
      <Note>{facts}</Note>
    </Item>
  );
}
