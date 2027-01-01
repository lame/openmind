import type { ReactNode } from 'react';
import { type Cents, negated, sumOf } from '../../domain/cents.ts';
import { dateText, dayText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Facts, Item, List, Note, Stack } from '../../ui/page.tsx';
import { useBasisText, useLineName, useMoney } from './facts.ts';
import type { Line } from './place.ts';

/** What a statement pays for, and how each amount was worked out. */
export function Lines({
  lines,
  currency,
  extra,
}: {
  lines: readonly Line[];
  currency: string;
  /** What can be done with a line. */
  extra?: (line: Line) => ReactNode;
}) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const nameOf = useLineName();
  const basisOf = useBasisText(currency);
  const money = useMoney(currency);
  if (lines.length === 0) {
    return <p>{texts.noLines}</p>;
  }
  return (
    <List>
      {lines.map((line) => (
        <Item
          key={`${line.about.type}:${line.about.of}`}
          actions={
            <>
              {extra?.(line)}
              <strong>{money(line.amount)}</strong>
            </>
          }
        >
          {nameOf(line)}
          {/* The others say their week. */}
          {!['hours', 'salary'].includes(line.about.type) && ` · ${dayText(line.day, language)}`}
          <Note>{basisOf(line)}</Note>
        </Item>
      ))}
    </List>
  );
}

/** The end of a statement: what it comes to, and when that was paid. */
export function Sums({
  sum: { total, carried, to_pay, paid },
  currency,
}: {
  sum: {
    readonly total: Cents;
    readonly carried: Cents;
    readonly to_pay: Cents;
    readonly paid?: {
      readonly on: string;
      readonly how: 'check' | 'bank' | 'cash' | 'payroll';
    } | null;
  };
  currency: string;
}) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const money = useMoney(currency);
  const left = sumOf([total, carried]);
  return (
    <Stack>
      <Facts
        facts={[
          ...(total === to_pay ? [] : [[texts.total, money(total)] as const]),
          [texts.pay, money(to_pay)],
        ]}
      />
      {carried < 0 && <Note>{texts.carried(money(negated(carried)))}</Note>}
      {left < 0 && <Note>{texts.leftOver(money(negated(left)))}</Note>}
      {paid != null && <p>{texts.paidThen(dateText(paid.on, language), texts.ways[paid.how])}</p>}
    </Stack>
  );
}
