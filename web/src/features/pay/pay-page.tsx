import { Link } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { type Cents, minus } from '../../domain/cents.ts';
import { hereText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { NotNow } from '../../parts/outages.tsx';
import { ActButton } from '../../parts/act.tsx';
import { useAgainWhile } from '../../parts/again-while.ts';
import { keepCode } from '../../parts/brought-code.ts';
import { OrderLines } from '../../parts/order-lines.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Onward, Page } from '../../ui/page.tsx';
import { useCleanAddress } from './clean-address.ts';
import { StripeForm } from './stripe-form.tsx';

type CardForm = Schemas['CardForm'];

export type Stage = 'fill_in' | 'preparing' | 'working' | 'closing' | 'paid' | 'over';

const STAGES: Readonly<Record<CardForm['state'], Stage>> = {
  starting: 'preparing',
  needs_client: 'fill_in',
  uncertain: 'fill_in',
  processing: 'working',
  cancelling: 'closing',
  succeeded: 'paid',
  failed: 'over',
  cancelled: 'over',
};

/** What there is to do. Once Stripe took the form, it is never shown again. */
export function stageOf(
  state: CardForm['state'],
  { hasForm, isTaken }: { hasForm: boolean; isTaken: boolean },
): Stage {
  const stage = STAGES[state];
  if (stage !== 'fill_in' && stage !== 'preparing') {
    return stage;
  }
  if (isTaken) {
    return 'working';
  }
  return hasForm ? 'fill_in' : 'preparing';
}

export function PayPage({ orderId }: { orderId: string }) {
  const texts = useMessages().payPage;
  const reading = useRead('/api/v1/checkout/card-form', { order_id: orderId });
  useCleanAddress();
  return (
    <Page title={texts.title}>
      <Shown reading={reading}>
        {(form) => (
          <>
            <OrderLines order={form.order} />
            <Paying form={form} again={reading.again} />
          </>
        )}
      </Shown>
    </Page>
  );
}

/** What opens the form. It stays when Stripe does not answer once, with all that was typed. */
function useSecret({ state, client_secret }: CardForm): string | null {
  const [first, setFirst] = useState(client_secret ?? null);
  // A payment that is over opens no form. A bill can have another payment after it.
  const isOver = STAGES[state] !== 'fill_in' && STAGES[state] !== 'preparing';
  const secret = isOver ? null : (first ?? client_secret ?? null);
  if (secret !== first) {
    setFirst(secret);
  }
  return secret;
}

function Paying({ form, again }: { form: CardForm; again: () => void }) {
  const { order_id } = form.order;
  const [isTaken, setIsTaken] = useState(false);
  const secret = useSecret(form);
  const { kept } = usePlatform();
  const stage = stageOf(form.state, { hasForm: secret !== null, isTaken });
  useAgainWhile(['preparing', 'working', 'closing'].includes(stage), again);
  // A bank may have sent the person back here, so it is asked for when the page opens too.
  const { act } = useAct('/api/v1/checkout/check');
  const latest = useRef(act);
  useEffect(() => {
    void latest.current({ order_id });
  }, [order_id]);
  useEffect(() => {
    if (stage === 'paid') {
      // A code that a link brought was for this.
      keepCode(kept, '');
    }
  }, [stage, kept]);
  if (form.pays_at === 'desk') {
    return <AtDesk />;
  }
  if (stage !== 'fill_in' || secret === null || form.public_key == null) {
    return <Became stage={stage} form={form} />;
  }
  return (
    <FillIn
      form={form}
      publicKey={form.public_key}
      secret={secret}
      onSent={(isTaken) => {
        setIsTaken(isTaken);
        void act({ order_id });
      }}
    />
  );
}

/** The card reader at the desk asks for a card, so there is nothing to fill in here. */
function AtDesk() {
  return <p role="status">{useMessages().payPage.atDesk}</p>;
}

function FillIn({
  form,
  publicKey,
  secret,
  onSent,
}: {
  form: CardForm;
  publicKey: string;
  secret: string;
  onSent: (isTaken: boolean) => void;
}) {
  const messages = useMessages();
  const texts = messages.payPage;
  const language = useLanguage();
  const { order_id, total, currency } = form.order;
  const money = (amount: Cents) => moneyText(amount, currency, language);
  const byCredit = minus(total, form.by_card);
  return (
    <>
      {form.declined && <Alert>{texts.declined}</Alert>}
      {form.keeps_card && <p>{texts.keepsCard}</p>}
      {form.place != null && <Kept place={form.place} />}
      {byCredit > 0 && <p>{messages.creditPage.paysPart(money(byCredit))}</p>}
      <StripeForm
        publicKey={publicKey}
        clientSecret={secret}
        goal="pay"
        isTryOut={form.is_try_out}
        back={`/pay/${order_id}`}
        submit={texts.pay(money(form.by_card))}
        onSent={onSent}
        more={
          <ActButton path="/api/v1/checkout/leave" input={{ order_id }}>
            {texts.leave}
          </ActButton>
        }
      />
    </>
  );
}

type Place = NonNullable<CardForm['place']>;

/** Until when the place is kept, which ends before the time to pay does. */
function Kept({ place: { state, kept_until, for_this_alone } }: { place: Place }) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const { now } = usePlatform();
  if (state === 'booked' || state === 'attended') {
    return <p>{texts.placeBooked}</p>;
  }
  const isKept = state === 'held' && kept_until != null && now() < new Date(kept_until);
  const [until, noMore] = for_this_alone
    ? [texts.timeKeptUntil, texts.timeKeptNoMore]
    : [texts.keptUntil, texts.keptNoMore];
  return <p>{isKept ? until(hereText(kept_until, language)) : noMore}</p>;
}

function useOutcome({ state, for_this_alone }: Place): string {
  const texts = useMessages().payPage;
  switch (state) {
    case 'booked':
    case 'attended':
    case 'no_show':
      return texts.placeBooked;
    case 'waitlisted':
      return texts.placeWaits;
    case 'offered':
      return texts.placeOffered;
    case 'held':
    case 'cancelled':
    case 'late_cancelled':
      return for_this_alone ? texts.timeGone : texts.placeGone;
  }
}

/** Money for a class can come too late for it, and nobody should find that out at the door. */
function PaidPlace({ place }: { place: Place }) {
  const texts = useMessages().payPage;
  return (
    <>
      <p role="status">{useOutcome(place)}</p>
      <Onward>
        <Link to="/bookings">{texts.toBookings}</Link>
      </Onward>
    </>
  );
}

function useOver({ failure, is_bill }: CardForm): string {
  const texts = useMessages().payPage;
  if (failure === 'sent_back') {
    return texts.sentBack;
  }
  return is_bill ? texts.stillOwed : texts.over;
}

/** Where to go from a payment that has ended. */
function GoOn({ stage, form }: { stage: Stage; form: CardForm }) {
  const texts = useMessages().payPage;
  if (stage !== 'paid' && stage !== 'over') {
    return null;
  }
  if (form.place != null) {
    // One that is still kept can be paid for from there.
    return stage === 'paid' ? (
      <PaidPlace place={form.place} />
    ) : (
      <>
        {form.place.state === 'booked' && <p>{texts.placeBooked}</p>}
        <Onward>
          <Link to="/bookings">{texts.toBookings}</Link>
        </Onward>
      </>
    );
  }
  return stage === 'paid' || form.is_bill ? (
    <Onward>
      <Link to="/account">{texts.toAccount}</Link>
    </Onward>
  ) : (
    <Onward>
      <Link to="/prices">{texts.toShop}</Link>
    </Onward>
  );
}

function Became({ stage, form }: { stage: Stage; form: CardForm }) {
  const { payPage: texts, outages } = useMessages();
  const over = useOver(form);
  const said = {
    fill_in: texts.preparing,
    preparing: texts.preparing,
    working: texts.working,
    closing: texts.closing,
    paid: form.order.total === 0 ? texts.free : texts.paid,
    over,
  }[stage];
  return (
    <>
      <p role="status">{said}</p>
      {stage === 'preparing' && (
        <NotNow what="cards" minutes={30}>
          {outages.form}
        </NotNow>
      )}
      <GoOn stage={stage} form={form} />
    </>
  );
}
