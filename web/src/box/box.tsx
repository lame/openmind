import { useEffect, useRef, useState } from 'react';
import { isPassing, type Schemas } from '../api/client.ts';
import { useAct, useRead } from '../api/hooks.ts';
import { minus } from '../domain/cents.ts';
import { moneyText } from '../domain/money.ts';
import type { Typed as FormTyped } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { useAgainAt, useAgainWhile } from '../parts/again-while.ts';
import { Form, TextField } from '../parts/form.tsx';
import { OrderLines } from '../parts/order-lines.tsx';
import { TryOut } from '../parts/try-out.tsx';
import { useRules } from '../parts/use-rules.ts';
import type { BoxForm, BoxStripe } from '../platform/box-form.ts';
import type { OpenRobotCheck } from '../platform/robot-check.ts';
import { Alert, Button, Note, Row } from '../ui/page.tsx';
import type { Drawn } from './look.ts';
import type { FromBox } from './messages.ts';
import type { PageAround } from './page-around.ts';
import { RobotCheck, useRobotCheck } from './robot-check.tsx';
import {
  NEW_CARD,
  Repeats,
  SavedCard,
  type SavedCardFacts,
  TypeCode,
  type Way,
} from './saved-card.tsx';

type Shown = Schemas['BoxShown'];

/** A try-out never gets the real one, whatever its key is. */
export type OpenStripe = (publicKey: string, isTryOut: boolean) => Promise<BoxStripe | null>;

export interface Around {
  readonly page: PageAround;
  readonly look: Drawn | undefined;
  readonly stripe: OpenStripe;
  readonly robots: OpenRobotCheck;
  readonly time: () => Date;
  /** Takes what an emailed code gave, and sends it with each later call. */
  readonly keepSecret: (secret: string) => void;
  /** The address of this box as a page of its own. */
  readonly outside: string;
}

/** Nothing is shown to a page that the order did not begin on. */
export function PayBox(around: Around) {
  const { outcome, again } = useRead('/api/v1/checkout/box/show');
  if (outcome === undefined) {
    return null;
  }
  if (outcome.type !== 'ok' && isPassing(outcome)) {
    return <Unreached offline={outcome.type === 'offline'} again={again} />;
  }
  if (outcome.type !== 'ok') {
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

function Unreached({ offline, again }: { offline: boolean; again: () => void }) {
  const messages = useMessages();
  return (
    <>
      <Alert>{offline ? messages.offline : messages.problems.service_unavailable}</Alert>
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
      tell({
        v: 1,
        type: 'height',
        px: Math.ceil(root.getBoundingClientRect().height),
      });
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

/** The page must not be closed while a card is asked, also after the button was pressed. */
function useBusy({ tell }: PageAround, shown: Shown) {
  // Once it was asked, what was shown before is old, and the next answer tells how it stands.
  const [asking, setAsking] = useState<'asking' | Shown | null>(null);
  const isBusy = asking === 'asking' || asking === shown || shown.now.type === 'working';
  const told = useRef(false);
  useEffect(() => {
    if (told.current !== isBusy) {
      told.current = isBusy;
      tell({ v: 1, type: 'busy', busy: isBusy });
    }
  }, [tell, isBusy]);
  const onBusy = (step: 'asking' | 'asked' | 'free') => {
    setAsking(step === 'free' ? null : step === 'asked' ? shown : step);
  };
  return { isBusy, onBusy };
}

function useStripe(open: OpenStripe, { public_key: publicKey, is_try_out: isTryOut }: Shown) {
  const [stripe, setStripe] = useState<BoxStripe | null | undefined>();
  useEffect(() => {
    let isGone = false;
    const opened = publicKey == null ? Promise.resolve(null) : open(publicKey, isTryOut);
    void opened.then((stripe) => {
      if (!isGone) {
        setStripe(stripe);
      }
    });
    return () => {
      isGone = true;
    };
  }, [open, publicKey, isTryOut]);
  return stripe;
}

function Known({ shown, again, ...around }: Around & { shown: Shown; again: () => void }) {
  const texts = useMessages().payPage;
  const { page, outside } = around;
  const stripe = useStripe(around.stripe, shown);
  const { isBusy, onBusy } = useBusy(page, shown);
  const tellAgain = useTelling(page, shown);
  const [sent, setSent] = useState(0);
  const [way, setWay] = useState<Way>(NEW_CARD);
  const onSend = () => {
    tellAgain();
    setSent((before) => before + 1);
  };
  const { now, order, buyer } = shown;
  const saved = {
    shown,
    way,
    onWay: setWay,
    onOpened: around.keepSecret,
    again,
    look: around.look,
    robots: around.robots,
  };
  const isUnderWay = now.type === 'working' || now.type === 'bank_check';
  useAgainWhile(isUnderWay || isBusy, again, `${now.type} ${String(sent)}`);
  useAgainAt(shown.ends_at, around.time, again);
  return (
    <>
      {shown.is_try_out && <TryOut />}
      <h1>{shown.studio}</h1>
      <p>{texts.boxFor(buyer.name, buyer.email)}</p>
      <OrderLines order={order} />
      <Where shown={shown} />
      {isTyping(shown) && <About shown={shown} />}
      {isTyping(shown) && (
        <Paying
          saved={saved}
          isBusy={isBusy}
          stripe={stripe}
          look={around.look}
          page={page}
          outside={outside}
          robots={around.robots}
          onSend={onSend}
          onBusy={onBusy}
        />
      )}
      {now.type === 'bank_check' && now.client_secret == null && <TypeCode {...saved} />}
      {now.type === 'bank_check' && now.client_secret != null && (
        <AtBank
          secret={now.client_secret}
          stripe={stripe}
          page={page}
          outside={outside}
          onSend={onSend}
          onBusy={onBusy}
        />
      )}
    </>
  );
}

/** With a new card, or with one the buyer keeps here. */
function Paying({
  saved,
  isBusy,
  ...card
}: Card & Steps & { saved: Omit<SavedCardFacts, 'isBusy'>; isBusy: boolean }) {
  const texts = useMessages().payPage;
  const { shown, way, onWay, again } = saved;
  const { onSend, onBusy } = card;
  if (way.type !== 'new_card') {
    return (
      <SavedCard
        {...saved}
        isBusy={isBusy}
        onPaying={() => {
          onBusy('asking');
          onSend();
        }}
        onPaid={(isTaken) => {
          onBusy(isTaken ? 'asked' : 'free');
          if (!isTaken) {
            again();
          }
        }}
      />
    );
  }
  return (
    <>
      <Typing shown={shown} onRefused={again} {...card} />
      {shown.has_saved_card && !isBusy && (
        <Button
          quiet
          onPress={() => {
            onWay({ type: 'code' });
          }}
        >
          {texts.boxSavedCard}
        </Button>
      )}
    </>
  );
}

/** What is taken from a card, now and later. */
function About({ shown }: { shown: Shown }) {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  const { by_card, order } = shown;
  const byCredit = minus(order.total, by_card);
  return (
    <>
      {byCredit > 0 && <p>{texts.paysPart(moneyText(byCredit, order.currency, language))}</p>}
      <Repeats shown={shown} />
    </>
  );
}

/** Where the payment stands, in words. */
function Where({ shown: { now, is_bill: isBill } }: { shown: Shown }) {
  const texts = useMessages().payPage;
  switch (now.type) {
    case 'ready':
      return null;
    case 'declined':
      return (
        <Alert>
          {now.try_again ? texts.boxDeclined : isBill ? texts.boxStillOwed : texts.boxNoMore}
        </Alert>
      );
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

type Card = Pick<Around, 'look' | 'page' | 'outside' | 'robots'> & {
  stripe: BoxStripe | null | undefined;
};

function useForm(shown: Shown, { stripe, look }: Card) {
  const around = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState<BoxForm | null | undefined>();
  const language = useLanguage();
  const { by_card, order, keeps_card } = shown;
  const asked = {
    amount: by_card,
    currency: order.currency,
    keepsCard: keeps_card,
    language,
  };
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

interface Steps {
  readonly onSend: () => void;
  readonly onBusy: ReturnType<typeof useBusy>['onBusy'];
}

function Typing({
  shown,
  onSend,
  onBusy,
  onRefused,
  ...card
}: Card & Steps & { shown: Shown; onRefused: () => void }) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const { page, outside } = card;
  const { around, form } = useForm(shown, card);
  const robot = useRobotCheck({ shown, isShown: form != null }, card.look, card.robots);
  const acting = useAct('/api/v1/checkout/box/pay');
  const [state, setState] = useState<{ busy: boolean; wrong?: string }>({
    busy: false,
  });
  const { by_card, order, keeps_card } = shown;
  const pay = async (typed: FormTyped, form: BoxForm) => {
    if (robot.isNeeded && robot.answer === null) {
      robot.askFirst();
      return;
    }
    setState({ busy: true });
    onBusy('asking');
    const read = await form.read().catch(() => ({ wrong: '' }));
    if ('token' in read) {
      const email = keeps_card ? typed.text('email') : null;
      onSend();
      const outcome = await acting.act({
        with: { type: 'new_card', confirmation_token: read.token, email },
        robot_answer: robot.answer,
      });
      robot.again();
      if (outcome.type !== 'ok') {
        // The time may be over, or the order was left.
        onRefused();
      }
      onBusy(outcome.type === 'ok' ? 'asked' : 'free');
      setState({ busy: false });
    } else {
      setState({
        busy: false,
        wrong: read.wrong === '' ? texts.noForm : read.wrong,
      });
      onBusy('free');
    }
  };
  const { failure } = acting;
  return (
    <>
      {keeps_card && <p>{texts.keepsCard}</p>}
      {form === undefined && <Note>{texts.preparing}</Note>}
      {form === null && <Outside page={page} address={outside} />}
      <PayForm
        isReady={form != null}
        acting={{ busy: state.busy || acting.busy, failure }}
        submit={texts.pay(moneyText(by_card, order.currency, language))}
        asksEmail={keeps_card}
        robot={<RobotCheck robot={robot} />}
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

/** Stands for the card, which Stripe's own form checks. */
const SOME_CARD = { type: 'new_card', confirmation_token: '-' } as const;
const MARKS = { 'with.email': ['email'] };

function PayForm({
  isReady,
  acting,
  submit,
  asksEmail,
  robot,
  onSend,
  children,
}: {
  isReady: boolean;
  acting: Parameters<typeof Form>[0]['acting'];
  submit: string;
  asksEmail: boolean;
  robot: React.ReactNode;
  onSend: (typed: FormTyped) => void;
  children: React.ReactNode;
}) {
  const texts = useMessages().payPage;
  const check = useRules('/api/v1/checkout/box/pay', (typed) => ({
    with: { ...SOME_CARD, email: asksEmail ? typed.text('email') : null },
  }));
  return (
    <div hidden={!isReady}>
      <Form
        acting={acting}
        submit={submit}
        marks={MARKS}
        needs={asksEmail ? () => ['email'] : undefined}
        check={check}
        onSend={onSend}
      >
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
        {robot}
      </Form>
    </div>
  );
}

function AtBank({
  stripe,
  ...facts
}: Pick<Around, 'page' | 'outside'> &
  Steps & { secret: string; stripe: BoxStripe | null | undefined }) {
  if (stripe === undefined) {
    return null;
  }
  return stripe === null ? (
    <Outside page={facts.page} address={facts.outside} />
  ) : (
    <BankCheck key={facts.secret} stripe={stripe} {...facts} />
  );
}

/** Opens what the bank asks by itself once. After that, the person can open it again. */
function BankCheck({
  secret,
  stripe,
  page,
  outside,
  onSend,
  onBusy,
}: Pick<Around, 'page' | 'outside'> & Steps & { secret: string; stripe: BoxStripe }) {
  const texts = useMessages().payPage;
  const { act } = useAct('/api/v1/checkout/box/go-on');
  const [state, setState] = useState<'open' | 'closed' | 'failed'>('open');
  const leaving = useRef(new AbortController());
  const check = async () => {
    const { signal } = leaving.current;
    setState('open');
    onBusy('asking');
    const wasShown = await stripe.bankCheck(secret, signal).catch(() => false);
    if (signal.aborted) {
      return;
    }
    const outcome = await act({});
    onSend();
    setState(wasShown ? 'closed' : 'failed');
    onBusy(outcome.type === 'ok' ? 'asked' : 'free');
  };
  const latest = useRef(check);
  useEffect(() => {
    const here = new AbortController();
    leaving.current = here;
    void latest.current();
    return () => {
      here.abort();
    };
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
