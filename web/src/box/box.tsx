import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useAct, useRead } from '../api/hooks.ts';
import { moneyText } from '../domain/money.ts';
import type { Typed as FormTyped } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { useAgainWhile } from '../parts/again-while.ts';
import { Form, TextField } from '../parts/form.tsx';
import { OrderLines } from '../parts/order-lines.tsx';
import type { BoxForm, BoxStripe } from '../platform/box-form.ts';
import { Alert, Button, Note, Row } from '../ui/page.tsx';
import type { Drawn } from './look.ts';
import type { FromBox } from './messages.ts';
import type { PageAround } from './page-around.ts';

type Shown = Schemas['BoxShown'];

export interface Around {
  readonly page: PageAround;
  readonly look: Drawn | undefined;
  readonly stripe: (publicKey: string) => Promise<BoxStripe | null>;
  /** The address of this box as a page of its own. */
  readonly outside: string;
}

/** Nothing is shown to a page that the order did not begin on. */
export function PayBox(around: Around) {
  const { outcome, again } = useRead('/api/v1/checkout/box/show');
  if (outcome === undefined) {
    return null;
  }
  if (outcome.type === 'offline') {
    return <Unreached again={again} />;
  }
  if (outcome.type === 'problem') {
    return <Gone page={around.page} />;
  }
  const { origin } = around.page;
  return origin === null || origin === outcome.value.page ? (
    <Known shown={outcome.value} again={again} {...around} />
  ) : null;
}

/** We can't say what became of it, so nothing here may make someone pay twice. */
function Gone({ page: { tell } }: { page: PageAround }) {
  const texts = useMessages().payPage;
  useEffect(() => {
    tell({ v: 1, type: 'look_now' });
  }, [tell]);
  return <Alert>{texts.boxGone}</Alert>;
}

function Unreached({ again }: { again: () => void }) {
  const messages = useMessages();
  return (
    <>
      <Alert>{messages.offline}</Alert>
      <Button onPress={again}>{messages.tryAgain}</Button>
    </>
  );
}

const isTyping = ({ now }: Shown): boolean =>
  now.type === 'ready' || (now.type === 'declined' && now.try_again);

const newsOf = (now: Shown['now']): FromBox[] => {
  const look: FromBox = { v: 1, type: 'look_now' };
  switch (now.type) {
    case 'ready':
    case 'working':
    case 'bank_check':
      return [];
    case 'declined':
      return [{ v: 1, type: 'declined', tryAgain: now.try_again }, look];
    case 'paid':
    case 'sent_back':
      return [look];
    case 'over':
      return [{ v: 1, type: 'over' }];
  }
};

/** Tells the page how high the box is, and when it should look. It never says "paid". */
function useTelling({ tell }: PageAround, shown: Shown): () => void {
  useEffect(() => {
    tell({ v: 1, type: 'ready' });
    const root = document.documentElement;
    const sizes = new ResizeObserver(() => {
      tell({ v: 1, type: 'height', px: Math.ceil(root.getBoundingClientRect().height) });
    });
    sizes.observe(root);
    return () => {
      sizes.disconnect();
    };
  }, [tell]);
  const told = useRef('');
  useEffect(() => {
    const news = newsOf(shown.now);
    const words = JSON.stringify(news);
    if (words !== told.current) {
      told.current = words;
      for (const message of news) {
        tell(message);
      }
    }
  }, [tell, shown]);
  // A bank that says no twice is news twice.
  return () => {
    told.current = '';
  };
}

function useStripe(open: Around['stripe'], publicKey: string | null | undefined) {
  const [stripe, setStripe] = useState<BoxStripe | null | undefined>();
  useEffect(() => {
    let isGone = false;
    const opened = publicKey == null ? Promise.resolve(null) : open(publicKey);
    void opened.then((stripe) => {
      if (!isGone) {
        setStripe(stripe);
      }
    });
    return () => {
      isGone = true;
    };
  }, [open, publicKey]);
  return stripe;
}

function Known({ shown, again, ...around }: Around & { shown: Shown; again: () => void }) {
  const texts = useMessages().payPage;
  const { page, outside } = around;
  const stripe = useStripe(around.stripe, shown.public_key);
  const tellAgain = useTelling(page, shown);
  const [sent, setSent] = useState(0);
  const onSend = () => {
    tellAgain();
    setSent((before) => before + 1);
  };
  const { now, order, buyer } = shown;
  const isUnderWay = now.type === 'working' || now.type === 'bank_check';
  useAgainWhile(isUnderWay, again, `${now.type} ${String(sent)}`);
  return (
    <>
      <h1>{shown.studio}</h1>
      <p>{texts.boxFor(buyer.name, buyer.email)}</p>
      <OrderLines order={order} />
      <Where shown={shown} />
      {isTyping(shown) && (
        <Typing
          shown={shown}
          stripe={stripe}
          look={around.look}
          page={page}
          outside={outside}
          onSend={onSend}
        />
      )}
      {now.type === 'bank_check' && stripe === null && <Outside page={page} address={outside} />}
      {now.type === 'bank_check' && stripe != null && (
        <BankCheck
          key={now.client_secret}
          secret={now.client_secret}
          stripe={stripe}
          page={page}
          outside={outside}
          onSend={onSend}
        />
      )}
    </>
  );
}

/** Where the payment stands, in words. */
function Where({ shown: { now } }: { shown: Shown }) {
  const texts = useMessages().payPage;
  switch (now.type) {
    case 'ready':
      return null;
    case 'declined':
      return <Alert>{now.try_again ? texts.boxDeclined : texts.boxNoMore}</Alert>;
    case 'working':
      return <p role="status">{texts.working}</p>;
    case 'bank_check':
      return <p role="status">{texts.boxBank}</p>;
    case 'paid':
      return <p role="status">{texts.paid}</p>;
    case 'sent_back':
      return <p role="status">{texts.sentBack}</p>;
    case 'over':
      return <Alert>{texts.boxOver}</Alert>;
  }
}

/** Some browsers and some pages keep a part of Stripe from working in a frame. */
function Outside({ page, address }: { page: PageAround; address: string }) {
  const texts = useMessages().payPage;
  const { origin, tell } = page;
  useEffect(() => {
    tell({ v: 1, type: 'continue_outside', url: address });
  }, [tell, address]);
  return (
    <>
      <Alert>{texts.boxNoForm}</Alert>
      {origin !== null && (
        <p>
          <a href={address} target="_blank" rel="noreferrer">
            {texts.boxOutside}
          </a>
        </p>
      )}
    </>
  );
}

type Card = Pick<Around, 'look' | 'page' | 'outside'> & { stripe: BoxStripe | null | undefined };

function useForm(shown: Shown, { stripe, look }: Card) {
  const around = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState<BoxForm | null | undefined>();
  const language = useLanguage();
  const { by_card, order, keeps_card } = shown;
  const asked = { amount: by_card, currency: order.currency, keepsCard: keeps_card, language };
  const facts = JSON.stringify(asked);
  const latest = useRef({ asked, look });
  useEffect(() => {
    latest.current = { asked, look };
  });
  useEffect(() => {
    if (stripe == null) {
      return;
    }
    // Each form has a place of its own, because the one before it may still be going away.
    const place = document.createElement('div');
    around.current?.append(place);
    let isGone = false;
    let made: BoxForm | null = null;
    void stripe
      .form({ ...latest.current.asked, look: latest.current.look?.form, place })
      .then((form) => {
        made = form;
        if (isGone) {
          form?.close();
        } else {
          setForm(form);
        }
      });
    return () => {
      isGone = true;
      made?.close();
      place.remove();
    };
  }, [stripe, facts]);
  useEffect(() => {
    if (look !== undefined) {
      form?.draw(look.form);
    }
  }, [form, look]);
  return { around, form: stripe === null ? null : form };
}

function Typing({ shown, onSend, ...card }: Card & { shown: Shown; onSend: () => void }) {
  const messages = useMessages();
  const texts = messages.payPage;
  const language = useLanguage();
  const { page, outside } = card;
  const { around, form } = useForm(shown, card);
  const acting = useAct('/api/v1/checkout/box/pay');
  const [state, setState] = useState<{ busy: boolean; wrong?: string }>({ busy: false });
  const { by_card, order, keeps_card } = shown;
  const money = (amount: number) => moneyText(amount, order.currency, language);
  const pay = async (typed: FormTyped, form: BoxForm) => {
    setState({ busy: true });
    page.tell({ v: 1, type: 'busy', busy: true });
    const read = await form.read().catch(() => ({ wrong: '' }));
    if ('token' in read) {
      const email = keeps_card ? typed.text('email') : null;
      onSend();
      await acting.act({ confirmation_token: read.token, email });
      setState({ busy: false });
    } else {
      setState({ busy: false, wrong: read.wrong === '' ? texts.noForm : read.wrong });
    }
    page.tell({ v: 1, type: 'busy', busy: false });
  };
  const { failure } = acting;
  return (
    <>
      {order.total > by_card && <p>{messages.creditPage.paysPart(money(order.total - by_card))}</p>}
      {keeps_card && <p>{texts.keepsCard}</p>}
      {form === undefined && <Note>{texts.preparing}</Note>}
      {form === null && <Outside page={page} address={outside} />}
      <PayForm
        isReady={form != null}
        acting={{ busy: state.busy || acting.busy, failure }}
        submit={texts.pay(money(by_card))}
        asksEmail={keeps_card}
        onSend={(typed) => {
          if (form != null) {
            void pay(typed, form);
          }
        }}
      >
        <div ref={around} />
        {state.wrong !== undefined && <Alert>{state.wrong}</Alert>}
      </PayForm>
    </>
  );
}

function PayForm({
  isReady,
  acting,
  submit,
  asksEmail,
  onSend,
  children,
}: {
  isReady: boolean;
  acting: Parameters<typeof Form>[0]['acting'];
  submit: string;
  asksEmail: boolean;
  onSend: (typed: FormTyped) => void;
  children: React.ReactNode;
}) {
  const texts = useMessages().payPage;
  return (
    <div hidden={!isReady}>
      <Form acting={acting} submit={submit} onSend={onSend}>
        {children}
        {asksEmail && (
          <TextField
            name="email"
            type="email"
            autoComplete="email"
            label={texts.boxEmail}
            hint={texts.boxEmailHint}
          />
        )}
      </Form>
    </div>
  );
}

/** Opens what the bank asks by itself once. After that, the person can open it again. */
function BankCheck({
  secret,
  stripe,
  page,
  outside,
  onSend,
}: Pick<Around, 'page' | 'outside'> & {
  secret: string;
  stripe: BoxStripe;
  onSend: () => void;
}) {
  const texts = useMessages().payPage;
  const { act } = useAct('/api/v1/checkout/box/go-on');
  const [state, setState] = useState<'open' | 'closed' | 'failed'>('open');
  const check = async () => {
    setState('open');
    page.tell({ v: 1, type: 'busy', busy: true });
    const wasShown = await stripe.bankCheck(secret).catch(() => false);
    await act({});
    onSend();
    setState(wasShown ? 'closed' : 'failed');
    page.tell({ v: 1, type: 'busy', busy: false });
  };
  const latest = useRef(check);
  useEffect(() => {
    void latest.current();
  }, []);
  return (
    <>
      {state === 'failed' && <Outside page={page} address={outside} />}
      {state !== 'open' && (
        <Row>
          <Button onPress={() => void check()}>{texts.boxBankAgain}</Button>
        </Row>
      )}
    </>
  );
}
