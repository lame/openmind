import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';

export type Report = Schemas['MonthReport'];
type Line = Report['lines'][number];
type Todo = Report['to_do'][number];

/** What an account is called. What a person wrote down goes by what it was for. */
export function useAccountName(): (account: string, expense?: Line['expense']) => string {
  const { booksPage, monthPage } = useMessages();
  const names: Readonly<Record<string, string>> = booksPage.accounts;
  return (account, expense) =>
    expense == null ? (names[account] ?? account) : monthPage.kinds[expense];
}

/** What a month brought and cost, beside the month before and the same one a year before. */
export function Compared({ report }: { report: Report }) {
  const { booksPage: texts, monthPage } = useMessages();
  const language = useLanguage();
  const nameOf = useAccountName();
  const { lines, income, costs, result, tax, has_before, has_year_before, currency } = report;
  const cells = ({ amount, before, year_before }: Line['amounts']) =>
    [amount, ...(has_before ? [before] : []), ...(has_year_before ? [year_before] : [])].map(
      (one) => moneyText(one, currency, language),
    );
  const rowsOf = (group: Line['group']) =>
    lines
      .filter((line) => line.group === group)
      .map(({ account, expense, amounts }) => ({
        id: `${account} ${expense ?? ''}`,
        cells: [nameOf(account, expense), ...cells(amounts)],
      }));
  const sum = (id: string, name: string, amounts: Line['amounts']) => ({
    id,
    cells: [<strong key="name">{name}</strong>, ...cells(amounts)],
  });
  const heads = [
    texts.what,
    report.state === 'not_over' ? monthPage.soFar : texts.amount,
    ...(has_before ? [monthPage.before] : []),
    ...(has_year_before ? [monthPage.yearBefore] : []),
  ];
  const hasTax = tax.amount !== 0 || tax.before !== 0 || tax.year_before !== 0;
  return (
    <Section title={texts.earned}>
      <Note>{texts.earnedWhy}</Note>
      {lines.length === 0 && !hasTax ? (
        <Note>{texts.nothing}</Note>
      ) : (
        <Table
          heads={heads}
          rows={[
            ...rowsOf('income'),
            sum('income', texts.income, income),
            ...rowsOf('cost'),
            sum('costs', texts.costs, costs),
            sum('result', texts.result, result),
            ...(hasTax ? [{ id: 'tax', cells: [monthPage.tax, ...cells(tax)] }] : []),
          ]}
        />
      )}
    </Section>
  );
}

/** What to look at before a month is closed. Nothing of it is in the way. */
export function BeforeClosing({ report: { to_do } }: { report: Report }) {
  const texts = useMessages().monthPage;
  return to_do.length === 0 ? null : (
    <Section title={texts.first}>
      <Note>{texts.firstWhy}</Note>
      <List>
        {to_do.map((one) => (
          <Item key={JSON.stringify(one)}>
            <OneTodo todo={one} />
          </Item>
        ))}
      </List>
    </Section>
  );
}

function OneTodo({ todo }: { todo: Todo }) {
  const texts = useMessages().monthPage;
  switch (todo.what) {
    case 'pay_not_released':
      return (
        <Link to="/staff-pay" search={{ studio: todo.studio_id, view: 'period', day: todo.day }}>
          {texts.pay(todo.people, todo.studio)}
        </Link>
      );
    case 'cash_not_counted':
      return (
        <Link to="/cash" search={{ studio: todo.studio_id }}>
          {texts.cash(todo.studio)}
        </Link>
      );
    case 'expense_missing':
      return texts.missing(texts.kinds[todo.expense]);
    case 'stripe_not_read':
      return texts.stripe;
    case 'books_off':
      return texts.off;
  }
}
