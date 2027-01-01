import type { Schemas } from '../api/client.ts';
import { type Cents, minus, sumOf, times } from '../domain/cents.ts';
import { inLanguage } from '../domain/copy.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Item, List, Note } from '../ui/page.tsx';
import { useOwnLanguage } from './company.ts';
import { BoughtCard } from './gift-cards.tsx';

type Order = Schemas['OrderInfo'];
type Line = Order['lines'][number];

/** What a line is called. A membership and joining it have the same name on the server. */
export function useLineName(): (line: Line) => string {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return ({ name, gives }) => {
    const said = inLanguage(name, language, own) ?? '';
    return gives.type === 'sign_up_fee' ? texts.signingUp(said) : said;
  };
}

/** Each line as in the list of prices. Tax that comes on top has a line of its own. */
export function OrderLines({
  order,
  showsCodes = true,
}: {
  order: Order;
  /** Of gift cards. The buyer and the desk may see them, others who see the sale may not. */
  showsCodes?: boolean;
}) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const nameOf = useLineName();
  const money = (amount: Cents) => moneyText(amount, order.currency, language);
  const { subtotal, discount, tip, tax, total } = order;
  const isOnTop = total !== minus(sumOf([subtotal, tip]), discount);
  return (
    <List>
      {order.lines.map((line) => {
        const said = nameOf(line);
        return (
          <Item key={line.order_line_id}>
            {line.quantity > 1 ? `${said} × ${line.quantity}` : said}
            {` · ${money(minus(times(line.unit, line.quantity), line.discount))}`}
            {line.discount > 0 && (
              <Note>{texts.lessThan(money(times(line.unit, line.quantity)))}</Note>
            )}
            {line.gift_card != null && <BoughtCard card={line.gift_card} showsCode={showsCodes} />}
          </Item>
        );
      })}
      {tax > 0 && isOnTop && <Item>{`${texts.tax} · ${money(tax)}`}</Item>}
      {tip > 0 && <Item>{`${texts.tip} · ${money(tip)}`}</Item>}
      <Item>
        <strong>{`${texts.total} · ${money(total)}`}</strong>
        {tax > 0 && !isOnTop && <Note>{texts.taxWithin(money(tax))}</Note>}
      </Item>
    </List>
  );
}
