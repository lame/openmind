import { useState } from 'react';
import type { Api, Failure, Outcome, Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { type Cents, negated, sumOf, ZERO } from '../../domain/cents.ts';
import { csvOf } from '../../domain/csv.ts';
import { amountText } from '../../domain/money.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { Failed } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Row, Section } from '../../ui/page.tsx';
import { type Report, useAccountName } from './month.tsx';

type Entry = Schemas['JournalInfo'];
type Texts = Messages['monthPage'];
type Line = Entry['lines'][number];
type NameOf = (line: Line) => string;
type Owners = Schemas['MoneyStatement']['merchants'];

/** Far more parts than a month of any studio has. */
const MOST_PARTS = 200;

type Journal = { readonly entries: readonly Entry[] } | { readonly failure: Failure };

/** The journal comes in parts, and a file with some of them missing would be wrong. */
async function readAll(api: Api, { merchant_id, from, until }: Report): Promise<Journal> {
  const entries: Entry[] = [];
  let after: string | null = null;
  for (let part = 0; part < MOST_PARTS; part += 1) {
    const outcome: Outcome<Schemas['Journal']> = await api.read('/api/v1/money/journal', {
      merchant_id,
      from,
      until,
      after,
    });
    if (outcome.type !== 'ok') {
      return { failure: outcome };
    }
    entries.push(...outcome.value.items);
    after = outcome.value.next ?? null;
    if (after === null) {
      return { entries };
    }
  }
  return { failure: { type: 'offline' } };
}

const debit = (amount: Cents, currency: string) => (amount > 0 ? amountText(amount, currency) : '');
const credit = (amount: Cents, currency: string) => debit(negated(amount), currency);

/** Every line of every entry. */
const linesOf = (entries: readonly Entry[], currency: string, texts: Texts, nameOf: NameOf) =>
  csvOf([
    texts.lineHeads,
    ...entries.flatMap((entry) =>
      entry.lines.map((line) => [
        entry.day,
        entry.entry_id,
        texts.entries[entry.kind],
        entry.studio ?? '',
        nameOf(line),
        debit(line.amount, currency),
        credit(line.amount, currency),
        entry.payee ?? '',
        entry.source_id,
      ]),
    ),
  ]);

/** Each account once, as one entry for the month. Debits and credits are the same in the end. */
const sumsOf = (entries: readonly Entry[], currency: string, texts: Texts, nameOf: NameOf) => {
  const sums = new Map<string, Cents>();
  for (const line of entries.flatMap(({ lines }) => lines)) {
    const name = nameOf(line);
    sums.set(name, sumOf([sums.get(name) ?? ZERO, line.amount]));
  }
  const moved = [...sums].filter(([, amount]) => amount !== 0);
  return csvOf([
    texts.sumHeads,
    ...moved.map(([name, amount]) => [name, debit(amount, currency), credit(amount, currency)]),
  ]);
};

/** The books of a month as files, for the accountant. */
export function ForAccountant({
  report,
  month,
  owners,
}: {
  report: Report;
  month: string;
  owners: Owners;
}) {
  const { monthPage: texts, booksPage } = useMessages();
  const accountName = useAccountName();
  const nameOf = ({ account, other_merchant_id }: Line): string => {
    const other = owners.find((one) => one.merchant_id === other_merchant_id);
    const name = accountName(account);
    return other === undefined ? name : booksPage.ofStudio(name, other.name);
  };
  const api = useApi();
  const { saveText } = usePlatform();
  const [failure, setFailure] = useState<Failure>();
  const [busy, setBusy] = useState(false);
  const save = async (name: string, made: typeof linesOf) => {
    setBusy(true);
    setFailure(undefined);
    const journal = await readAll(api, report);
    setBusy(false);
    if ('failure' in journal) {
      setFailure(journal.failure);
    } else {
      saveText(made(journal.entries, report.currency, texts, nameOf), `${name}-${month}.csv`);
    }
  };
  return (
    <Section title={texts.accountant}>
      <Note>{report.state === 'closed' ? texts.accountantWhy : texts.accountantOpen}</Note>
      <Row>
        <Button quiet busy={busy} onPress={() => void save(texts.sumsFile, sumsOf)}>
          {texts.sums}
        </Button>
        <Button quiet busy={busy} onPress={() => void save(texts.linesFile, linesOf)}>
          {texts.lines}
        </Button>
      </Row>
      <Failed failure={failure} />
    </Section>
  );
}
