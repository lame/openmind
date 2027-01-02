import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { ZERO } from '../../domain/cents.ts';
import { amountOf, amountText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField, TextField } from '../../parts/form.tsx';
import { useKeptChoice } from '../../parts/kept.tsx';

type Plan = Schemas['OptionPlan'];

const PAID = [
  'at_booking',
  'deposit',
  'after',
  'invoice',
] as const satisfies readonly Schemas['PaidWhen'][];
const KEPT = ['late_or_no_show', 'never'] as const satisfies readonly Schemas['DepositKept'][];
const DEPOSIT = 'option.deposit';

const paidIn = (typed: Typed) =>
  PAID.find((one) => one === typed.text('option.paid')) ?? 'at_booking';

/** When a session is paid, with what each way needs to know. */
export function readPaid(
  typed: Typed,
  currency: string,
): Pick<Plan, 'paid' | 'pay_days' | 'deposit'> {
  const paid = paidIn(typed);
  return {
    paid,
    pay_days: paid === 'invoice' ? typed.number('option.pay_days') : null,
    deposit:
      paid === 'deposit'
        ? {
            amount: amountOf(typed.text(DEPOSIT), currency) ?? ZERO,
            kept: KEPT.find((one) => one === typed.text('option.kept')) ?? 'never',
          }
        : null,
  };
}

/** A deposit is an amount above zero. */
export const wrongDeposit = (typed: Typed, currency: string): string[] =>
  paidIn(typed) === 'deposit' && (amountOf(typed.text(DEPOSIT), currency) ?? ZERO) === 0
    ? [DEPOSIT]
    : [];

/** Asks only for what the chosen way needs. */
export function WhenPaid({ plan, currency }: { plan: Plan; currency: string }) {
  const texts = useMessages().optionsPage;
  const [paid, setPaid] = useState<string>(useKeptChoice('option.paid', PAID, plan.paid));
  const { deposit } = plan;
  return (
    <>
      <SelectField
        name="option.paid"
        label={texts.paid}
        value={plan.paid}
        choices={PAID.map((one) => [one, texts.paidWhen[one]])}
        onPick={setPaid}
      />
      {paid === 'invoice' && (
        <TextField
          name="option.pay_days"
          type="number"
          label={texts.payDays}
          hint={texts.payDaysHint}
          value={plan.pay_days ?? 14}
        />
      )}
      {paid === 'deposit' && (
        <>
          <TextField
            name={DEPOSIT}
            label={texts.deposit(currency)}
            hint={texts.depositHint}
            inputMode="text"
            value={deposit == null ? '' : amountText(deposit.amount, currency)}
          />
          <SelectField
            name="option.kept"
            label={texts.kept}
            value={deposit?.kept ?? 'late_or_no_show'}
            choices={KEPT.map((one) => [one, texts.keptWhen[one]])}
          />
        </>
      )}
    </>
  );
}
