import type { Schemas } from '../api/client.ts';
import type { ActPath } from '../api/client.ts';
import { type Acting, useRead } from '../api/hooks.ts';
import type { Cents } from '../domain/cents.ts';
import { dateText } from '../domain/days.ts';
import { giftAmount, type GiftAmounts } from '../domain/gift.ts';
import { amountText, moneyText } from '../domain/money.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Note, Row, Stack } from '../ui/page.tsx';
import { OpenForm } from './act.tsx';
import { Form, TextField } from './form.tsx';
import { Shown } from './shown.tsx';
import { found } from './use-rules.ts';

type Card = Schemas['GiftCardInfo'];
type State = Pick<Acting<ActPath>, 'busy' | 'failure'>;

/** Which amounts there are, in words. */
function useAmounts({ choices, custom }: GiftAmounts, currency: string): string {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  const money = (amount: Cents) => moneyText(amount, currency, language);
  return [
    choices.length === 0 ? '' : texts.choices(choices.map(money).join(', ')),
    custom == null ? '' : texts.between(money(custom.least), money(custom.most)),
  ]
    .filter((one) => one !== '')
    .join(' ');
}

const IDLE: State = { busy: false, failure: undefined };

/** Asks what a gift card is to be worth. */
export function ChooseAmount({
  name,
  terms,
  currency,
  submit,
  acting = IDLE,
  onAmount,
}: {
  name: string;
  terms: GiftAmounts;
  currency: string;
  submit: string;
  acting?: State;
  /** Says whether it is done. */
  onAmount: (amount: Cents) => Promise<boolean> | boolean;
}) {
  const texts = useMessages().creditPage;
  const hint = useAmounts(terms, currency);
  const amountIn = (typed: Typed) => giftAmount(typed.text('amount'), terms, currency);
  return (
    <OpenForm label={texts.choose} said={texts.chooseOf(name)} title={name}>
      {(close, cancel) => (
        <Form
          acting={acting}
          submit={submit}
          marks={{ 'lines.amount': ['amount'] }}
          needs={() => ['amount']}
          check={(typed) => (amountIn(typed) === null ? [found('amount', 'wrong_form')] : [])}
          onSend={(typed) => {
            const amount = amountIn(typed);
            if (amount !== null) {
              void Promise.resolve(onAmount(amount)).then((isDone) => {
                if (isDone) {
                  close();
                }
              });
            }
          }}
          more={cancel}
        >
          <TextField
            name="amount"
            label={texts.worth(currency)}
            hint={hint}
            suggestions={terms.choices.map((one) => amountText(one, currency))}
          />
        </Form>
      )}
    </OpenForm>
  );
}

/** Whether a gift card that was bought can still be used, and its code. */
export function BoughtCard({ card, showsCode }: { card: Card; showsCode: boolean }) {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  const { state, stopped, last_day, gift_card_id } = card;
  const isGood = state === 'active';
  const until = last_day == null ? '' : texts.until(dateText(last_day, language));
  return (
    <>
      <Note>{isGood ? until : stopped ? texts.cardStopped : texts.states[state]}</Note>
      {isGood && showsCode && (
        <OpenForm label={texts.showCode} isShow>
          {(_, close) => (
            <Stack>
              <Code id={gift_card_id} />
              <Note>{texts.showCodeWhy}</Note>
              <Row>{close}</Row>
            </Stack>
          )}
        </OpenForm>
      )}
    </>
  );
}

function Code({ id }: { id: string }) {
  return (
    <Shown reading={useRead('/api/v1/gift-cards/code', { gift_card_id: id })}>
      {({ code }) => <strong>{code}</strong>}
    </Shown>
  );
}
