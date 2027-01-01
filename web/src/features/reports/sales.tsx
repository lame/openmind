import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, ZERO } from '../../domain/cents.ts';
import { amountText, moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { type Around, type SalesSum, type Shown as OneNumber, useNumbers } from './facts.ts';
import { Compared, Download, Numbers } from './parts.tsx';
import { type SalesBehind, tidy } from './place.ts';

type Sales = Schemas['SalesReport'];

/** What was sold, and what went back. */
export function SalesReport({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  return (
    <Shown reading={useRead('/api/v1/reports/sales', around.asked)}>
      {(report) => (
        <>
          <Compared days={report} before={report.before} />
          <Note>{texts.withoutTax}</Note>
          {around.missesMoney && <Note>{texts.missesMoney}</Note>}
          <Sums report={report} around={around} />
          <Section title={texts.byProduct}>
            {report.by_product.length === 0 ? (
              <Note>{texts.nothingSold}</Note>
            ) : (
              <Products report={report} around={around} />
            )}
          </Section>
          {report.by_service.length > 0 && (
            <Section title={texts.worthByService}>
              <Worth of={texts.service} lines={report.by_service} currency={report.currency} />
            </Section>
          )}
          <Download view="sales" days={report} rows={() => fileOf(report, texts)} />
        </>
      )}
    </Shown>
  );
}

const useMoney = (currency: string) => {
  const language = useLanguage();
  return (amount: Cents): string => moneyText(amount, currency, language);
};

/** Those that a studio may never have are left out then. */
const IF_ANY: readonly (keyof SalesSum)[] = ['gift_cards', 'tips', 'tax', 'discounts'];

function Sums({ report, around }: { report: Sales; around: Around }) {
  const { count } = useNumbers();
  const money = useMoney(report.currency);
  const { total: now, before } = report;
  const then = before.sum;
  const amount = (name: Exclude<keyof SalesSum, 'orders'>, orders?: SalesBehind): OneNumber[] =>
    IF_ANY.includes(name) && now[name] === 0 && then[name] === 0
      ? []
      : [
          {
            name,
            now: money(now[name]),
            before: money(then[name]),
            // Nothing stands behind a zero.
            ...(orders !== undefined && now[name] !== 0 && { orders }),
          },
        ];
  return (
    <Numbers
      around={around}
      numbers={[
        ...amount('sold', 'sold'),
        { name: 'orders', now: count(now.orders), before: count(then.orders) },
        ...amount('refunded', 'refunded'),
        ...amount('visits_worth'),
        ...amount('discounts', 'discounts'),
        ...amount('gift_cards', 'gift_cards'),
        ...amount('tips', 'tips'),
        ...amount('tax'),
      ]}
    />
  );
}

function Products({ report, around }: { report: Sales; around: Around }) {
  const texts = useMessages().reportsPage;
  const { count } = useNumbers();
  const money = useMoney(report.currency);
  return (
    <Table
      heads={[texts.product, texts.howMany, texts.names.sold, texts.names.refunded]}
      rows={report.by_product.map((line) => {
        const amount = (orders: 'sold' | 'refunded') =>
          line[orders] === 0 ? (
            money(ZERO)
          ) : (
            <Link
              key={orders}
              to="/reports"
              search={tidy({ ...around.place, orders, product: line.product_id })}
              aria-label={`${money(line[orders])}. ${texts.moreOf(texts.orders[orders], line.name)}`}
            >
              {money(line[orders])}
            </Link>
          );
        return {
          id: line.product_id,
          cells: [line.name, count(line.count), amount('sold'), amount('refunded')],
        };
      })}
    />
  );
}

/** What each instructor's sessions brought in, below what they taught. */
export function WorthByInstructor({ around }: { around: Around }) {
  const texts = useMessages().reportsPage;
  return (
    <Shown isQuiet reading={useRead('/api/v1/reports/sales', around.asked)}>
      {({ by_instructor: lines, currency }) =>
        lines.length > 0 && (
          <Section title={texts.names.visits_worth}>
            <Note>{texts.why.visits_worth}</Note>
            {around.missesMoney && <Note>{texts.missesMoney}</Note>}
            <Worth of={texts.instructor} lines={lines} currency={currency} />
          </Section>
        )
      }
    </Shown>
  );
}

function Worth({
  of,
  lines,
  currency,
}: {
  of: string;
  lines: Sales['by_service'];
  currency: string;
}) {
  const texts = useMessages().reportsPage;
  const money = useMoney(currency);
  return (
    <Table
      heads={[of, texts.names.visits_worth]}
      rows={lines.map(({ id, name, worth }) => ({ id, cells: [name, money(worth)] }))}
    />
  );
}

const IN_FILE = [
  'sold',
  'discounts',
  'refunded',
  'gift_cards',
  'tips',
  'tax',
  'visits_worth',
] as const;

/** Amounts are plain, such as "150.00", and the head of the column has the currency. */
function fileOf(report: Sales, texts: Messages['reportsPage']) {
  const { names } = texts;
  const { currency } = report;
  const plain = (amount: Cents): string => amountText(amount, currency);
  const all = (part: string, sum: SalesSum) => [
    part,
    '',
    sum.orders,
    '',
    ...IN_FILE.map((one) => plain(sum[one])),
  ];
  const worthOf =
    (part: string) =>
    ({ name, worth }: Sales['by_service'][number]) => [
      part,
      name,
      ...Array<string>(IN_FILE.length + 1).fill(''),
      plain(worth),
    ];
  return [
    [
      texts.part,
      texts.name,
      names.orders,
      texts.howMany,
      ...IN_FILE.map((one) => `${names[one]} (${currency})`),
    ],
    all(texts.allTogether, report.total),
    all(texts.theDaysBefore, report.before.sum),
    ...report.by_product.map(({ name, count, sold, discounts, refunded }) => [
      texts.byProduct,
      name,
      '',
      count,
      ...[sold, discounts, refunded].map(plain),
    ]),
    ...report.by_service.map(worthOf(texts.worthByService)),
    ...report.by_instructor.map(worthOf(texts.byInstructor)),
  ];
}
