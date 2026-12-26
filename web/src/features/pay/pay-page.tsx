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
import { Alert, Item, List, Note, Page } from '../../ui/page.tsx';
import { useCleanAddress } from './clean-address.ts';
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
            <Bought order={form.order} />
            <Paying form={form} again={reading.again} />
          </>
        )}
      </Shown>
    </Page>
  );
}

/** Each line as in the list of prices. Tax that comes on top has a line of its own. */
function Bought({ order }: { order: Order }) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const money = (amount: number) => moneyText(amount, order.currency, language);
  const { subtotal, discount, tip, tax, total } = order;
  const isOnTop = total !== subtotal - discount + tip;
  return (
    <List>
      {order.lines.map((line) => {
        const name = inLanguage(line.name, language, own) ?? '';
        const said = line.gives.type === 'sign_up_fee' ? texts.signingUp(name) : name;
        return (
          <Item key={line.order_line_id}>
            {line.quantity > 1 ? `${said} × ${line.quantity}` : said}
            {` · ${money(line.unit * line.quantity - line.discount)}`}
          </Item>
        );
      })}
      {tax > 0 && isOnTop && <Item>{`${texts.tax} · ${money(tax)}`}</Item>}
      <Item>
        <strong>{`${texts.total} · ${money(total)}`}</strong>
        {tax > 0 && !isOnTop && <Note>{texts.taxWithin(money(tax))}</Note>}
      </Item>
    </List>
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
  const stage = stageOf(form.state, { hasForm: secret !== null, isTaken });
  useAgainWhile(['preparing', 'working', 'closing'].includes(stage), again);
  // A bank may have sent the person back here, so it is asked for when the page opens too.
  const { act } = useAct('/api/v1/checkout/check');
  const latest = useRef(act);
  useEffect(() => {
    void latest.current({ order_id });
  }, [order_id]);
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
  const texts = useMessages().payPage;
  const language = useLanguage();
  const { order_id, total, currency } = form.order;
  return (
    <>
      {form.declined && <Alert>{texts.declined}</Alert>}
      {form.keeps_card && <p>{texts.keepsCard}</p>}
      <StripeForm
        publicKey={publicKey}
        clientSecret={secret}
        goal="pay"
        back={`/pay/${order_id}`}
        submit={texts.pay(moneyText(total, currency, language))}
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

function useOver({ failure, is_bill }: CardForm): string {
  const texts = useMessages().payPage;
  if (failure === 'sent_back') {
    return texts.sentBack;
  }
  return is_bill ? texts.stillOwed : texts.over;
}

function Became({ stage, form }: { stage: Stage; form: CardForm }) {
  const texts = useMessages().payPage;
  const over = useOver(form);
  const said = {
    fill_in: texts.preparing,
    preparing: texts.preparing,
    working: texts.working,
    closing: texts.closing,
    paid: form.order.total === 0 ? texts.free : texts.paid,
    over,
  }[stage];
  const toAccount = stage === 'paid' || (stage === 'over' && form.is_bill);
  return (
    <>
      <p role="status">{said}</p>
      {toAccount && <Link to="/account">{texts.toAccount}</Link>}
      {stage === 'over' && !form.is_bill && <Link to="/prices">{texts.toShop}</Link>}
    </>
  );
}
