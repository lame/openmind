import { Link } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Facts, Page } from '../../ui/page.tsx';
import { StripeForm } from './stripe-form.tsx';

type CardForm = Schemas['CardForm'];
type Order = Schemas['OrderInfo'];

const FIRST_WAIT = 2_000;
const LONGEST_WAIT = 60_000;

/** Reads again after a while, and then after twice as long, for as long as something is under way. */
function useAgainWhile(isUnderWay: boolean, again: () => void): void {
  const latest = useRef(again);
  useEffect(() => {
    latest.current = again;
  });
  useEffect(() => {
    if (!isUnderWay) {
      return;
    }
    let timer: ReturnType<typeof setTimeout>;
    const wait = (time: number) => {
      timer = setTimeout(() => {
        latest.current();
        wait(Math.min(time * 2, LONGEST_WAIT));
      }, time);
    };
    wait(FIRST_WAIT);
    return () => {
      clearTimeout(timer);
    };
  }, [isUnderWay]);
}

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

/** What there is to do. Once the form was sent, it is never shown again: it went through. */
export function stageOf(form: Pick<CardForm, 'state' | 'client_secret'>, isSent: boolean): Stage {
  const stage = STAGES[form.state];
  if (stage !== 'fill_in' && stage !== 'preparing') {
    return stage;
  }
  if (isSent) {
    return 'working';
  }
  return form.client_secret == null ? 'preparing' : 'fill_in';
}

/**
 * Asks Stripe what became of it: when the page opens, because a bank may have sent the person back
 * here, and again once there is news. Answers whether the money was sent back.
 */
function useChecked(orderId: string, isNews: boolean): boolean {
  const { act } = useAct('/api/v1/checkout/check');
  const [wasSentBack, setWasSentBack] = useState(false);
  const latest = useRef(act);
  useEffect(() => {
    void latest.current({ order_id: orderId }).then((outcome) => {
      const failure = outcome.type === 'ok' ? outcome.value.payment?.failure : null;
      setWasSentBack(failure === 'sent_back');
    });
  }, [orderId, isNews]);
  return wasSentBack;
}

export function PayPage({ orderId }: { orderId: string }) {
  const texts = useMessages().payPage;
  const { outcome } = useRead('/api/v1/me/orders');
  const orders = outcome?.type === 'ok' ? outcome.value.items : [];
  const order = orders.find((one) => one.order_id === orderId);
  const reading = useRead('/api/v1/checkout/card-form', { order_id: orderId });
  return (
    <Page title={texts.title}>
      {order !== undefined && <Bought order={order} />}
      <Shown reading={reading}>
        {(form) => <Paying form={form} order={order} orderId={orderId} again={reading.again} />}
      </Shown>
    </Page>
  );
}

function Bought({ order }: { order: Order }) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const money = (amount: number) => moneyText(amount, order.currency, language);
  const lines = order.lines.map((line) => {
    const name = inLanguage(line.name, language, own) ?? '';
    return [line.quantity > 1 ? `${name} × ${line.quantity}` : name, money(line.total)] as const;
  });
  const tax = order.tax > 0 ? [[texts.tax, money(order.tax)] as const] : [];
  return <Facts facts={[...lines, ...tax, [texts.total, money(order.total)]]} />;
}

function Paying({
  form,
  order,
  orderId,
  again,
}: {
  form: CardForm;
  order: Order | undefined;
  orderId: string;
  again: () => void;
}) {
  const [isSent, setIsSent] = useState(false);
  const stage = stageOf(form, isSent);
  useAgainWhile(['preparing', 'working', 'closing'].includes(stage), again);
  const wasSentBack = useChecked(orderId, isSent || stage === 'over');
  return stage === 'fill_in' && form.client_secret != null ? (
    <FillIn
      form={form}
      secret={form.client_secret}
      order={order}
      orderId={orderId}
      onSent={() => {
        setIsSent(true);
      }}
    />
  ) : (
    <Became stage={stage} wasSentBack={wasSentBack} />
  );
}

function FillIn({
  form,
  secret,
  order,
  orderId,
  onSent,
}: {
  form: CardForm;
  secret: string;
  order: Order | undefined;
  orderId: string;
  onSent: () => void;
}) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const price = order === undefined ? '' : moneyText(order.total, order.currency, language);
  return (
    <>
      {form.declined && <Alert>{texts.declined}</Alert>}
      {form.keeps_card && <p>{texts.keepsCard}</p>}
      <StripeForm
        publicKey={form.public_key}
        clientSecret={secret}
        goal="pay"
        back={`/pay/${orderId}`}
        submit={texts.pay(price).trim()}
        onSent={onSent}
        more={
          <ActButton path="/api/v1/checkout/leave" input={{ order_id: orderId }}>
            {texts.leave}
          </ActButton>
        }
      />
    </>
  );
}

function Became({ stage, wasSentBack }: { stage: Stage; wasSentBack: boolean }) {
  const texts = useMessages().payPage;
  const said = {
    fill_in: texts.preparing,
    preparing: texts.preparing,
    working: texts.working,
    closing: texts.closing,
    paid: texts.paid,
    over: wasSentBack ? texts.sentBack : texts.over,
  }[stage];
  return (
    <>
      <p role="status">{said}</p>
      {stage === 'paid' && <Link to="/account">{texts.toAccount}</Link>}
      {stage === 'over' && <Link to="/prices">{texts.toShop}</Link>}
    </>
  );
}
