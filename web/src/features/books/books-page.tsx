import { useRead } from '../../api/hooks.ts';
import type { Schemas } from '../../api/client.ts';
import type { Cents } from '../../domain/cents.ts';
import { dayIn } from '../../domain/days.ts';
import { firstDay, lastDay, monthAfter, monthOf, monthText } from '../../domain/months.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Button, Note, Page, Row, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { ForAccountant } from './accountant.tsx';
import { AtStripe } from './at-stripe.tsx';
import { Expenses } from './expenses.tsx';
import { BeforeClosing, Compared, type Report } from './month.tsx';
import { SecondCount } from './second-count.tsx';

type Statement = Schemas['MoneyStatement'];
type Line = Statement['standing'][number];

export interface BooksPlace {
  readonly merchant?: string | undefined;
  readonly month?: string | undefined;
}

/** What a month brought and cost, and what the studio has and owes at its end. */
export function BooksPage({
  place,
  onGo,
}: {
  place: BooksPlace;
  onGo: (place: BooksPlace) => void;
}) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const { now, timeZone } = usePlatform();
  const month = place.month ?? monthOf(dayIn(timeZone, now()));
  const whose = place.merchant === undefined ? {} : { merchant_id: place.merchant };
  const days = { from: firstDay(month), until: lastDay(month) };
  const reading = useRead('/api/v1/money/statement', { ...whose, ...days });
  const go = (by: 1 | -1) => () => {
    onGo({ ...place, month: monthAfter(month, by) });
  };
  return (
    <Page title={texts.title}>
      <Row>
        <Button quiet onPress={go(-1)}>
          {texts.before}
        </Button>
        <Button quiet onPress={go(1)}>
          {texts.next}
        </Button>
      </Row>
      <h2>{monthText(month, language)}</h2>
      <Shown reading={reading}>
        {(statement) => (
          <>
            {statement.merchants.length > 1 && (
              <Select
                name="merchant"
                label={texts.whose}
                value={statement.merchant_id}
                choices={statement.merchants.map((one) => [one.merchant_id, one.name])}
                onPick={(merchant) => {
                  onGo({ ...place, merchant });
                }}
              />
            )}
            <SecondCount statement={statement} />
            <Month statement={statement} month={month} />
            <AtStripe merchant={statement.merchant_id} />
          </>
        )}
      </Shown>
    </Page>
  );
}

function useRows(statement: Statement) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const priced = (amount: Cents) => moneyText(amount, statement.currency, language);
  const names: Readonly<Record<string, string>> = texts.accounts;
  const nameOf = ({ account, other_merchant_id }: Line): string => {
    const name = names[account] ?? account;
    const other = statement.merchants.find((one) => one.merchant_id === other_merchant_id);
    return other === undefined ? name : texts.ofStudio(name, other.name);
  };
  return (group: Line['group']) =>
    statement.standing
      .filter((line) => line.group === group)
      .map((line) => ({
        id: `${line.account} ${line.other_merchant_id ?? ''}`,
        cells: [nameOf(line), priced(line.amount)],
      }));
}

/** What the studio has and owes at the end of the month. */
function Standing({ statement }: { statement: Statement }) {
  const texts = useMessages().booksPage;
  const rowsOf = useRows(statement);
  const heads = [texts.what, texts.amount];
  const [has, owes] = [rowsOf('has'), rowsOf('owes')];
  return (
    <>
      {has.length > 0 && (
        <Section title={texts.has}>
          <Table heads={heads} rows={has} />
        </Section>
      )}
      {owes.length > 0 && (
        <Section title={texts.owes}>
          <Table heads={heads} rows={owes} />
        </Section>
      )}
    </>
  );
}

/** What happened in the month, and what is to be done with it. */
function Month({ statement, month }: { statement: Statement; month: string }) {
  const edits = canFor(useMe(), 'money.edit', null);
  const { merchant_id } = statement;
  const reading = useRead('/api/v1/money/month', { merchant_id, month: firstDay(month) });
  return (
    <Shown reading={reading}>
      {(report) => (
        <>
          <Compared report={report} />
          <Expenses report={report} edits={edits} />
          <Standing statement={statement} />
          <BeforeClosing report={report} />
          <Closing report={report} month={month} edits={edits} />
          <ForAccountant report={report} month={month} owners={statement.merchants} />
        </>
      )}
    </Shown>
  );
}

/** A month that is over can be closed, once. */
function Closing({
  report: { merchant_id, state, until: through },
  month,
  edits,
}: {
  report: Report;
  month: string;
  edits: boolean;
}) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  if (state === 'closed') {
    return <Note>{texts.closed}</Note>;
  }
  if (state === 'not_over' || !edits) {
    return null;
  }
  return (
    <Row>
      <OpenForm label={texts.close} title={`${texts.close}: ${monthText(month, language)}`}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/money/close-month"
            read={() => ({ merchant_id, through })}
            submit={texts.close}
            onDone={close}
            more={cancel}
          >
            <p>{texts.closeWhy}</p>
          </ActForm>
        )}
      </OpenForm>
    </Row>
  );
}
