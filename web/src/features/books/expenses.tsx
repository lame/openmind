import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { ZERO } from '../../domain/cents.ts';
import { dateText } from '../../domain/days.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';
import type { Report } from './month.tsx';

type Expense = Schemas['ExpenseInfo'];
type Added = Schemas['ExpenseAdded'];

const KINDS = [
  'rent',
  'utilities',
  'supplies',
  'marketing',
  'software',
  'insurance',
  'wages',
  'tax',
  'other',
  'sales_tax',
  'tips',
] as const;

/** The bills of a month that a person wrote down, and writing down another. */
export function Expenses({ report, edits }: { report: Report; edits: boolean }) {
  const texts = useMessages().monthPage;
  const language = useLanguage();
  const { merchant_id, from, until } = report;
  const [countsOn, setCountsOn] = useState<string>();
  // Otherwise nothing would change here, and it would be written down twice.
  const isElsewhere = countsOn !== undefined && (countsOn < from || countsOn > until);
  const onAdded = ({ counts_on }: Added) => {
    setCountsOn(counts_on);
  };
  return (
    <Section title={texts.expenses}>
      <Note>{texts.expensesWhy}</Note>
      <Shown reading={useRead('/api/v1/money/expenses', { merchant_id, from, until })}>
        {({ items, has_more }) => (
          <>
            {items.length === 0 && <p>{texts.noExpenses}</p>}
            <List>
              {items.map((one) => (
                <OneExpense
                  onAdded={onAdded}
                  key={`${one.expense_id} ${one.counts_on}`}
                  expense={one}
                  report={report}
                  edits={edits}
                />
              ))}
            </List>
            {has_more && <Note>{texts.moreExpenses}</Note>}
          </>
        )}
      </Shown>
      {edits && (
        <Row>
          <Write report={report} label={texts.write} onAdded={onAdded} />
        </Row>
      )}
      <p role="status">{isElsewhere && texts.elsewhere(dateText(countsOn, language))}</p>
    </Section>
  );
}

function OneExpense({
  expense,
  report,
  edits,
  onAdded,
}: Wanted & { expense: Expense; edits: boolean }) {
  const texts = useMessages().monthPage;
  const language = useLanguage();
  const price = moneyText(expense.amount, report.currency, language);
  const day = dateText(expense.day, language);
  const bill = `${expense.payee}, ${price}, ${day}`;
  const said = [
    day,
    expense.counts_on === expense.day
      ? null
      : texts.countsOn(dateText(expense.counts_on, language)),
    expense.from === 'drawer' ? texts.fromDrawer : null,
    expense.studio,
    expense.note,
    expense.is_removed ? texts.takenBack : null,
  ];
  return (
    <Item
      actions={
        edits &&
        !expense.is_removed && (
          <>
            <Write
              report={report}
              label={texts.again}
              said={texts.againSaid(bill)}
              onAdded={onAdded}
              like={expense}
            />
            <TakeBack expense={expense} said={texts.takeBackSaid(bill)} report={report} />
          </>
        )
      }
    >
      {texts.kinds[expense.kind]}: {expense.payee}, <strong>{price}</strong>
      <Note>{said.filter((one) => one != null).join(' · ')}</Note>
    </Item>
  );
}

function TakeBack({ expense, said, report }: { expense: Expense; said: string; report: Report }) {
  const texts = useMessages().monthPage;
  return (
    <OpenForm label={texts.takeBack} said={said}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/money/expenses/remove"
          submit={texts.takeBack}
          read={() => ({ expense_id: expense.expense_id })}
          onDone={close}
          more={cancel}
        >
          <p>{report.state === 'closed' ? texts.takeBackLate : texts.takeBackWhy}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}

interface Wanted {
  readonly report: Report;
  readonly onAdded: (added: Added) => void;
  /** To write the same down once more, such as next month's rent. */
  readonly like?: Expense;
}

function Write({ label, said, onAdded, ...wanted }: Wanted & { label: string; said?: string }) {
  const texts = useMessages().monthPage;
  return (
    <OpenForm label={label} title={texts.write} {...(said !== undefined && { said })}>
      {(close, cancel) => (
        <WriteForm
          {...wanted}
          onDone={(added) => {
            onAdded(added);
            close();
          }}
          cancel={cancel}
        />
      )}
    </OpenForm>
  );
}

interface Asked extends Omit<Wanted, 'onAdded'> {
  readonly onDone: (added: Added) => void;
  readonly cancel: ReactNode;
}

/**
 * The day it was most likely paid: today, or the last day of the month that is looked at. The same
 * once more is a new bill, and not one of a month that is over.
 */
const likelyDay = ({ from, until, state, today }: Report, isAgain: boolean): string =>
  isAgain || state !== 'over' || today < from ? today : until;

/** What stands in the fields at first. */
const atFirst = (like: Expense | undefined, currency: string) =>
  like === undefined
    ? { kind: 'rent', payee: '', amount: '', from: 'bank', studio: '' }
    : { ...like, amount: amountText(like.amount, currency), studio: like.studio_id ?? '' };

function WriteForm({ report, like, onDone, cancel }: Asked) {
  const texts = useMessages().monthPage;
  const { currency, merchant_id, studios } = report;
  const day = likelyDay(report, like !== undefined);
  const first = atFirst(like, currency);
  const only = studios.length === 1 ? studios[0]?.studio_id : undefined;
  return (
    <ActForm
      path="/api/v1/money/expenses/add"
      needs={(typed) => [
        'payee',
        'amount',
        'day',
        ...(only === undefined && typed.text('from') === 'drawer' ? ['studio_id'] : []),
      ]}
      misfits={(typed) => (amountOf(typed.text('amount'), currency) === null ? ['amount'] : [])}
      read={(typed) => ({
        merchant_id,
        studio_id: only ?? typed.maybe('studio_id'),
        day: typed.text('day'),
        kind: KINDS.find((one) => one === typed.text('kind')) ?? 'other',
        payee: typed.text('payee'),
        amount: amountOf(typed.text('amount'), currency) ?? ZERO,
        from: typed.text('from') === 'drawer' ? 'drawer' : 'bank',
        note: typed.maybe('note'),
      })}
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="kind"
        label={texts.kind}
        hint={texts.kindHint}
        choices={KINDS.map((one) => [one, texts.kinds[one]])}
        value={first.kind}
      />
      <TextField name="payee" label={texts.payee} value={first.payee} />
      <TextField name="amount" label={texts.price(currency)} value={first.amount} />
      <TextField name="day" type="date" label={texts.day} hint={texts.dayHint} value={day} />
      <ChoicesField
        name="from"
        kind="one"
        label={texts.from}
        chosen={[first.from]}
        choices={[
          ['bank', texts.fromBank],
          ['drawer', texts.fromDrawer],
        ]}
      />
      {only === undefined && (
        <SelectField
          name="studio_id"
          label={texts.studio}
          choices={[
            ['', texts.noStudio],
            ...studios.map(({ studio_id, name }) => [studio_id, name] as const),
          ]}
          value={first.studio}
        />
      )}
      <TextField name="note" label={texts.note} />
    </ActForm>
  );
}
