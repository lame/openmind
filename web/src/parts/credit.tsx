import type { Schemas } from '../api/client.ts';
import type { Cents } from '../domain/cents.ts';
import { momentText } from '../domain/days.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Item, List, Note } from '../ui/page.tsx';

type Credit = Schemas['CreditInfo'];

/** What can be spent at a studio, or `undefined` if there is nothing. */
export const creditAt = (items: readonly Credit[], studio: string): Credit | undefined =>
  items.find(
    ({ studio_ids, left, followed }) => studio_ids.includes(studio) && left > 0 && !followed,
  );

/** What someone has to spend, and how it came and went. */
export function CreditList({ items }: { items: readonly Credit[] }) {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  return items.map(
    ({ merchant_id, merchant_name, currency, time_zone, left, stopped, followed, moves }) => {
      const money = (amount: Cents) => moneyText(amount, currency, language);
      return (
        <div key={merchant_id}>
          <p>
            {items.length > 1 ? texts.leftAt(money(left), merchant_name) : texts.left(money(left))}
          </p>
          {stopped > 0 && <Note>{texts.stopped(money(stopped))}</Note>}
          {followed && <Note>{texts.notHereYet}</Note>}
          <details>
            <summary>{texts.history}</summary>
            <List>
              {moves.map(({ amount, reason, note, at }) => (
                <Item key={`${at} ${reason} ${amount}`}>
                  {`${money(amount)} · ${texts.reasons[reason]}`}
                  <Note>
                    {[momentText(at, language, time_zone), note ?? '']
                      .filter((one) => one !== '')
                      .join(' · ')}
                  </Note>
                </Item>
              ))}
            </List>
          </details>
        </div>
      );
    },
  );
}
