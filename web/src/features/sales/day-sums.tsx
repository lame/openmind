import type { Schemas } from '../../api/client.ts';
import { sumOf } from '../../domain/cents.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Note } from '../../ui/page.tsx';

type Day = Schemas['SalesDay'];

/** What some days brought in together. Amounts of two currencies have no sum, so each has its own. */
export function Sums({ days }: { days: readonly Day[] }) {
  const currencies = [...new Set(days.map(({ currency }) => currency))];
  return currencies.map((currency) => (
    <Sum
      key={currency}
      currency={currency}
      days={days.filter((day) => day.currency === currency)}
    />
  ));
}

function Sum({ currency, days }: { currency: string; days: readonly Day[] }) {
  const texts = useMessages().salesPage;
  const language = useLanguage();
  const sales = days.reduce((sum, day) => sum + day.sales, 0);
  const total = moneyText(sumOf(days.map((day) => day.total)), currency, language);
  const back = sumOf(days.map((day) => day.paid_back));
  return (
    <div>
      <strong>{`${texts.sales(sales)} · ${total}`}</strong>
      {back > 0 && <Note>{texts.wentBack(moneyText(back, currency, language))}</Note>}
    </div>
  );
}
