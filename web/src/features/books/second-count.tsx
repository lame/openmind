import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Statement = Schemas['MoneyStatement'];
type Mismatch = Schemas['Mismatch'];

/** Debts are below zero in the books, so more of them reads as less. */
const reads = ({ part, over }: Mismatch): number =>
  part === 'entries' || part === 'receivable' ? over : -over;

/** What the books said when they were counted a second time. */
export function SecondCount({ statement }: { statement: Statement }) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const { check, currency } = statement;
  if (check == null) {
    return null;
  }
  const when = momentText(check.at, language);
  if (check.off.length === 0) {
    return <Note>{texts.checked(when)}</Note>;
  }
  const byHowMuch = (amount: number) => {
    const price = moneyText(Math.abs(amount), currency, language);
    return amount > 0 ? texts.tooMuch(price) : texts.tooLittle(price);
  };
  return (
    <Section title={texts.off}>
      <Note>{texts.offWhy(when)}</Note>
      <List>
        {check.off.map((one) => (
          <Item key={one.part}>{`${texts.offParts[one.part]}: ${byHowMuch(reads(one))}`}</Item>
        ))}
      </List>
    </Section>
  );
}
