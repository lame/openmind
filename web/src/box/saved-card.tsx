import { type ReactNode, useEffect, useRef } from 'react';
import type { Schemas } from '../api/client.ts';
import { useAct } from '../api/hooks.ts';
import { dateText } from '../domain/days.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { ActButton, ActForm } from '../parts/act.tsx';
import { cardText } from '../parts/cards.ts';
import { ChoicesField, Form, TextField } from '../parts/form.tsx';
import type { OpenRobotCheck } from '../platform/robot-check.ts';
import { Button, Note, Row } from '../ui/page.tsx';
import type { Drawn } from './look.ts';
import { RobotCheck, useRobotCheck } from './robot-check.tsx';

type Shown = Schemas['BoxShown'];
type Cards = readonly Schemas['CardInBox'][];

/** How long the code is good, and the how manieth it is. */
interface Sent {
  readonly minutes: number;
  readonly count: number;
}

/**
 * How someone pays. A code is asked for and typed while the form for a new card is away, so nobody
 * types a card where the code belongs.
 */
export type Way =
  | { readonly type: 'new_card' }
  | { readonly type: 'code'; readonly sent?: Sent }
  | { readonly type: 'cards'; readonly cards: Cards };

export const NEW_CARD: Way = { type: 'new_card' };

export interface SavedCardFacts {
  readonly shown: Shown;
  readonly way: Way;
  /** A card is being asked, so nothing else can be begun. */
  readonly isBusy: boolean;
  readonly onWay: (way: Way) => void;
  /** Keeps what the code gave, for each later call. */
  readonly onOpened: (secret: string) => void;
  /** What stands on the server may be another thing now. */
  readonly again: () => void;
  readonly look: Drawn | undefined;
  readonly robots: OpenRobotCheck;
}

/** What a membership takes later on. */
export function Repeats({ shown: { repeats, order } }: { shown: Shown }) {
  const messages = useMessages();
  const language = useLanguage();
  if (repeats == null) {
    return null;
  }
  const { every } = repeats;
  const price = moneyText(repeats.price, order.currency, language);
  const often = messages.shopPage.every(every.type, every.count);
  return <p>{messages.payPage.repeats(price, often, dateText(repeats.next_on, language))}</p>;
}

/** What was pressed is gone, so the keyboard goes on in the first field of what came instead. */
function Focused({ children }: { children: ReactNode }) {
  const around = useRef<HTMLDivElement>(null);
  useEffect(() => {
    around.current?.querySelector('input')?.focus();
  }, []);
  return <div ref={around}>{children}</div>;
}

function AskCode({ onWay, count = 0 }: Pick<SavedCardFacts, 'onWay'> & { count?: number }) {
  const texts = useMessages().payPage;
  return (
    <ActButton
      path="/api/v1/checkout/box/saved-card/start"
      input={{}}
      onDone={({ minutes }) => {
        onWay({ type: 'code', sent: { minutes, count: count + 1 } });
      }}
    >
      {count > 0 ? texts.boxNewCode : texts.boxSendCode}
    </ActButton>
  );
}

/** Also for a bank that waits for someone whose box was closed meanwhile. */
export function TypeCode({ shown, way, onWay, onOpened, again }: Omit<SavedCardFacts, 'isBusy'>) {
  const texts = useMessages().payPage;
  const sent = way.type === 'code' ? way.sent : undefined;
  const { email } = shown.buyer;
  const where = sent === undefined ? texts.boxCodeWhy(email) : texts.boxCodeSent(email, sent);
  return (
    <>
      <p role="status">{where}</p>
      {sent !== undefined && (
        // Each code gets an empty field, without what was wrong with the one before.
        <Focused key={sent.count}>
          <ActForm
            path="/api/v1/checkout/box/saved-card/open"
            read={(typed) => ({ code: typed.text('code') })}
            needs={(typed) => (typed.text('code') === '' ? ['code'] : [])}
            submit={texts.boxShowCards}
            onDone={({ secret, cards }) => {
              onOpened(secret);
              onWay({ type: 'cards', cards });
              again();
            }}
          >
            <TextField
              name="code"
              label={texts.boxCode}
              hint={texts.boxCodeHint}
              inputMode="numeric"
              autoComplete="one-time-code"
            />
          </ActForm>
        </Focused>
      )}
      <AskCode onWay={onWay} count={sent?.count ?? 0} />
      {shown.now.type === 'bank_check' && <Note>{texts.boxCodeElse}</Note>}
    </>
  );
}

export function SavedCard({
  onPaying,
  onPaid,
  ...facts
}: SavedCardFacts & {
  onPaying: () => void;
  onPaid: (isTaken: boolean) => void;
}) {
  const texts = useMessages().payPage;
  const { shown, way, onWay, isBusy } = facts;
  return (
    <>
      {way.type === 'cards' ? (
        <PickCard
          shown={shown}
          cards={way.cards}
          onWay={onWay}
          onPaying={onPaying}
          onPaid={onPaid}
          isBusy={isBusy}
          look={facts.look}
          robots={facts.robots}
        />
      ) : (
        <TypeCode {...facts} />
      )}
      {!isBusy && (
        <Row>
          <Button
            quiet
            onPress={() => {
              onWay(NEW_CARD);
            }}
          >
            {texts.boxNewCard}
          </Button>
        </Row>
      )}
    </>
  );
}

function PickCard({
  shown,
  cards,
  onWay,
  onPaying,
  onPaid,
  isBusy,
  look,
  robots,
}: Pick<SavedCardFacts, 'shown' | 'onWay' | 'isBusy' | 'look' | 'robots'> & {
  cards: Cards;
  onPaying: () => void;
  onPaid: (isTaken: boolean) => void;
}) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const isShown = cards.length > 0;
  const robot = useRobotCheck({ shown, isShown }, look, robots);
  const acting = useAct('/api/v1/checkout/box/pay');
  const pay = async (card_id: string) => {
    if (robot.isNeeded && robot.answer === null) {
      robot.askFirst();
      return;
    }
    onPaying();
    const outcome = await acting.act({
      with: { type: 'saved_card', card_id },
      robot_answer: robot.answer,
    });
    robot.again();
    onPaid(outcome.type === 'ok');
  };
  const [first] = cards;
  return first === undefined ? (
    <p>{texts.boxNoCards}</p>
  ) : (
    <>
      {shown.keeps_card && <p>{texts.boxCardForAll}</p>}
      <Focused>
        <Form
          acting={acting}
          submit={texts.pay(moneyText(shown.by_card, shown.order.currency, language))}
          onSend={(typed) => void pay(typed.text('card_id'))}
        >
          <ChoicesField
            kind="one"
            name="card_id"
            label={texts.boxWhichCard}
            chosen={[first.card_id]}
            choices={cards.map((card) => [card.card_id, cardText(card)])}
          />
          <RobotCheck robot={robot} />
        </Form>
      </Focused>
      {!isBusy && <AskCode onWay={onWay} count={1} />}
    </>
  );
}
