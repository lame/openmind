import type { Schemas } from '../api/client.ts';
import { inLanguage } from '../domain/copy.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Item, List, Note } from '../ui/page.tsx';
import { useOwnLanguage } from './company.ts';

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
export function OrderLines({ order }: { order: Order }) {
  const texts = useMessages().payPage;
  const language = useLanguage();
  const nameOf = useLineName();
  const money = (amount: number) => moneyText(amount, order.currency, language);
  const { subtotal, discount, tip, tax, total } = order;
  const isOnTop = total !== subtotal - discount + tip;
  return (
    <List>
      {order.lines.map((line) => {
        const said = nameOf(line);
        return (
          <Item key={line.order_line_id}>
            {line.quantity > 1 ? `${said} × ${line.quantity}` : said}
            {` · ${money(line.unit * line.quantity - line.discount)}`}
            {line.discount > 0 && <Note>{texts.lessThan(money(line.unit * line.quantity))}</Note>}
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
