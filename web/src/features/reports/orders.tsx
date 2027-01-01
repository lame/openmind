import { Link } from '@tanstack/react-router';
import { useState } from 'react';
import type { ReadInput, Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, Note } from '../../ui/page.tsx';
import type { Around } from './facts.ts';
import { CountedUntil, ListHead, OnePage } from './parts.tsx';
import type { SalesBehind } from './place.ts';

/** The orders behind one number of the sales. */
export function Orders({ around, number }: { around: Around; number: SalesBehind }) {
  const texts = useMessages().reportsPage;
  const { product } = around.place;
  return (
    <>
      <ListHead around={around} title={texts.orders[number]} />
      {product !== undefined && <OnlyOf product={product} around={around} />}
      <Lines
        asked={{
          ...around.asked,
          number,
          ...(product !== undefined && { product_id: product }),
        }}
      />
    </>
  );
}

/** What was sold. The report has its name. */
function OnlyOf({ product, around }: { product: string; around: Around }) {
  const texts = useMessages().reportsPage;
  return (
    <Shown isQuiet reading={useRead('/api/v1/reports/sales', around.asked)}>
      {({ by_product }) => {
        const name = by_product.find((one) => one.product_id === product)?.name;
        return name === undefined ? null : <p>{texts.onlyOf(name)}</p>;
      }}
    </Shown>
  );
}

type Asked = ReadInput<'/api/v1/reports/orders'>[0];

function Lines({ asked, isNext = false }: { asked: Asked; isNext?: boolean }) {
  const texts = useMessages().reportsPage;
  const [isLonger, setIsLonger] = useState(false);
  return (
    <Shown reading={useRead('/api/v1/reports/orders', asked)}>
      {({ items, has_more, counted_until, currency }) => {
        const last = items.at(-1);
        const next = has_more ? last : undefined;
        return (
          <>
            {!isNext && <CountedUntil moment={counted_until} />}
            {last === undefined && <Note>{texts.noOrders}</Note>}
            <OnePage isNext={isNext}>
              {items.map((line) => (
                <Line key={line.order_id} line={line} currency={currency} />
              ))}
            </OnePage>
            {next !== undefined && !isLonger && (
              <Button
                quiet
                onPress={() => {
                  setIsLonger(true);
                }}
              >
                {texts.more}
              </Button>
            )}
            {next !== undefined && isLonger && (
              <Lines isNext asked={{ ...asked, below: next.number }} />
            )}
          </>
        );
      }}
    </Shown>
  );
}

function Line({ line, currency }: { line: Schemas['ReportSale']; currency: string }) {
  const texts = useMessages().reportsPage;
  const language = useLanguage();
  const buyer = line.buyer_name ?? texts.noBuyer;
  return (
    <Item>
      <Link to="/sales/$order" params={{ order: line.order_id }}>
        {texts.orderOf(line.number, buyer)}
      </Link>{' '}
      <span>
        {moneyText(line.amount, currency, language)}, {dateText(line.on_day, language)}
      </span>
    </Item>
  );
}
