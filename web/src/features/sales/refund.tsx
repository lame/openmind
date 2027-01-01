import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { type Cents, minus, smaller, ZERO } from '../../domain/cents.ts';
import { momentText } from '../../domain/days.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Select } from '../../ui/field.tsx';
import { useLineName } from '../../parts/order-lines.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Order = Schemas['OrderInfo'];
type Payment = Order['payments'][number];
type Gives = Order['lines'][number]['gives']['type'];

/** Something that was paid for, or the tip, of which some can still go back. */
interface Part {
  readonly line: string | null;
  readonly name: string;
  readonly left: Cents;
  /** Whether the buyer has something of it that can end. */
  readonly canEnd: boolean;
  /** Whether some of it alone cannot go back. */
  readonly isWhole: boolean;
}

const CAN_END: readonly Gives[] = ['pass', 'membership', 'course'];

const leftOf = ({ amount, refunded, taken_back, paid_back_there }: Payment): Cents =>
  minus(minus(minus(amount, refunded), taken_back), paid_back_there);

const isPayable = ({ gift_card }: Order['lines'][number]): boolean =>
  gift_card == null || gift_card.state === 'active' || gift_card.state === 'void';

/** Each part of a sale that can still be paid back, whole or in part. */
function useParts(order: Order): Part[] {
  const texts = useMessages().payPage;
  const nameOf = useLineName();
  // A gift card that someone used, or that ran out, is not paid back.
  const lines = order.lines.filter(isPayable).map((line) => ({
    line: line.order_line_id,
    name: nameOf(line),
    left: minus(line.total, line.refunded),
    canEnd: CAN_END.includes(line.gives.type),
    isWhole: line.gift_card != null,
  }));
  const tip = {
    line: null,
    name: texts.tip,
    left: minus(order.tip, order.tip_refunded),
    canEnd: false,
    isWhole: false,
  };
  return [...lines, tip].filter(({ left }) => left > 0);
}

export function Refunds({ order, mayRefund }: { order: Order; mayRefund: boolean }) {
  const texts = useMessages().salesPage;
  const parts = useParts(order);
  const payments = order.payments.filter((one) => leftOf(one) > 0);
  const [first] = payments;
  return (
    <>
      {order.refunds.length > 0 && <PaidBack order={order} />}
      {mayRefund && first !== undefined && parts.length > 0 && (
        <Section title={texts.payBack}>
          <Row>
            {parts.map((part) => (
              <PayBack
                // After a refund there is less to pay back, so the form begins anew.
                key={`${part.line ?? 'tip'} ${part.left}`}
                order={order}
                part={part}
                payments={payments}
                first={first}
              />
            ))}
          </Row>
        </Section>
      )}
    </>
  );
}

function PaidBack({ order }: { order: Order }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  return (
    <Section title={texts.refunds}>
      <List>
        {order.refunds.map(({ refund_id, amount, back_to, state, at }) => (
          <Item key={refund_id}>
            {`${moneyText(amount, order.currency, language)} · ${texts.refundStates[state]}`}
            <Note>{`${texts.ways[back_to]} · ${momentText(at, language, order.time_zone)}`}</Note>
          </Item>
        ))}
      </List>
    </Section>
  );
}

const WAYS_BACK = ['original', 'cash', 'credit'] as const;
type Way = (typeof WAYS_BACK)[number];
const wasCredit = ({ with: way }: Payment): boolean => way === 'credit' || way === 'gift_card';
const wasNoted = ({ with: way }: Payment): boolean => way === 'check' || way === 'external';
/** Credit never becomes money again, and what was only noted takes an owner or an admin. */
const waysOf = (payment: Payment, order: Order, isAdmin: boolean): Way[] =>
  WAYS_BACK.filter((way) =>
    way === 'cash'
      ? !wasCredit(payment) && (isAdmin || !wasNoted(payment))
      : way !== 'credit' || order.buyer_id != null,
  );
const wayOf = (text: string): Way => WAYS_BACK.find((way) => way === text) ?? 'original';

/** What staff have to do. Whoever hands over money that became credit as well has paid twice. */
function hintOf(goesAs: Payment['with'], texts: Messages['salesPage']): string {
  if (goesAs === 'card') {
    return texts.cardTakesDays;
  }
  return goesAs === 'credit' ? texts.becomesCredit : texts.byHand;
}

const readRefund = (typed: Typed, currency: string) => ({
  amount: amountOf(typed.text('amount'), currency) ?? ZERO,
  payment_id: typed.text('payment_id'),
  back_to: wayOf(typed.text('back_to')),
  after: typed.text('after') === 'ends' ? ('ends' as const) : ('keeps' as const),
  reason: typed.text('reason'),
});

function PayBack({
  order,
  part,
  payments,
  first,
}: {
  order: Order;
  part: Part;
  payments: readonly Payment[];
  first: Payment;
}) {
  const messages = useMessages();
  const me = useMe();
  const texts = messages.salesPage;
  const language = useLanguage();
  const { order_id, currency } = order;
  const [picked, setPicked] = useState(first);
  const [way, setWay] = useState<Way>('original');
  const goesAs = way === 'original' ? picked.with : way;
  // No more than this thing cost, and no more than came with that payment.
  const most = smaller(part.left, leftOf(picked));
  const money = (amount: Cents) => moneyText(amount, currency, language);
  const { creditPage } = messages;
  const whole =
    part.left > most
      ? `${creditPage.whole} ${creditPage.wholeMore(money(minus(part.left, most)))}`
      : creditPage.whole;
  return (
    <OpenForm label={texts.backOf(part.name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/money/refund"
          submit={texts.payBack}
          needs={() => ['amount', 'reason', ...(part.canEnd ? ['after'] : [])]}
          misfits={(typed) => {
            const amount = amountOf(typed.text('amount'), currency) ?? ZERO;
            const fits = part.isWhole ? amount === most : amount > 0 && amount <= most;
            return fits ? [] : ['amount'];
          }}
          read={(typed) => ({
            order_id,
            order_line_id: part.line,
            ...readRefund(typed, currency),
          })}
          onDone={close}
          more={cancel}
        >
          <Select
            name="payment_id"
            label={texts.from}
            value={picked.payment_id}
            choices={payments.map((one) => [
              one.payment_id,
              `${texts.tenders[one.with]} · ${money(leftOf(one))}`,
            ])}
            onPick={(id) => {
              setPicked(payments.find(({ payment_id }) => payment_id === id) ?? first);
              setWay('original');
            }}
          />
          <TextField
            // Another payment has another amount to begin with.
            key={picked.payment_id}
            name="amount"
            label={texts.amount(currency)}
            hint={part.isWhole ? whole : texts.most(money(most))}
            value={amountText(most, currency)}
          />
          <SelectField
            name="back_to"
            label={texts.backTo}
            hint={hintOf(goesAs, texts)}
            value={way}
            onPick={(one) => {
              setWay(wayOf(one));
            }}
            choices={waysOf(picked, order, can(me, 'roles.edit')).map((one) => [
              one,
              texts.ways[one],
            ])}
          />
          {part.canEnd && (
            <ChoicesField
              name="after"
              label={texts.after}
              hint={texts.afterHint}
              kind="one"
              chosen={[]}
              choices={[
                ['keeps', texts.afters.keeps],
                ['ends', texts.afters.ends],
              ]}
            />
          )}
          <TextField name="reason" label={texts.reason} />
        </ActForm>
      )}
    </OpenForm>
  );
}
