import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Cents } from '../../domain/cents.ts';
import { dateText, dayIn } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { useOffText } from '../../parts/off.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note } from '../../ui/page.tsx';
import { PlanField } from './plan-field.tsx';
import { type RowForm, Rows } from './rows.tsx';

export type Code = Schemas['MarketingCodeInfo'];
const CODES = '/api/v1/marketing/codes';
const RESULTS = '/api/v1/marketing/codes/results';
export const SET_PLAN = '/api/v1/marketing/codes/set-plan';

/** Those that can be used now. None while they are not known. */
export function useWorkingCodes(): readonly Code[] {
  const { outcome } = useRead(CODES);
  return outcome?.type === 'ok' ? outcome.value.items.filter(({ works }) => works) : [];
}

/** Such as "SUMMER-10 · 10% off · until January 31", with the seller when there are several. */
export function useCodeText(): (code: Code) => string {
  const texts = useMessages().codesPage;
  const language = useLanguage();
  const offText = useOffText();
  const { outcome } = useRead(CODES);
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  const areMany = new Set(all.map(({ merchant_name }) => merchant_name)).size > 1;
  return ({ code, off, merchant_name, currency, time_zone, until }) => {
    // The end is the first moment without it.
    const last = until == null ? undefined : new Date(new Date(until).getTime() - 1);
    const end = last === undefined ? [] : [texts.until(dateText(dayIn(time_zone, last), language))];
    const seller = areMany ? [merchant_name] : [];
    return [code, offText(off, currency), ...seller, ...end].join(' · ');
  };
}

/** Codes with what each brought in. */
export function CodeRows({
  isShown = () => true,
  empty,
  withPlan = false,
  children,
}: {
  isShown?: (code: Code) => boolean;
  empty: string;
  /** Says to which plan each belongs. */
  withPlan?: boolean;
  /** What stands under the list. It gets every code. */
  children?: (codes: readonly Code[]) => ReactNode;
}) {
  const texts = useMessages().codesPage;
  const forms: readonly RowForm<Code>[] = [
    {
      label: texts.toPlan,
      show: ({ discount_id, plan_id }, close, cancel) => (
        <ActForm
          path={SET_PLAN}
          read={(typed) => ({ discount_id, plan_id: typed.maybe('plan_id') })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.toPlanMeans}</Note>
          <PlanField chosen={plan_id ?? null} />
        </ActForm>
      ),
    },
  ];
  return (
    <Shown reading={useRead(CODES)}>
      {({ items }) => (
        <>
          <Rows
            rows={items.filter(isShown)}
            idOf={({ discount_id }) => discount_id}
            nameOf={({ code }) => code}
            empty={empty}
            forms={() => forms}
          >
            {(code) => <CodeFacts code={code} withPlan={withPlan} />}
          </Rows>
          {children?.(items)}
        </>
      )}
    </Shown>
  );
}

function CodeFacts({ code, withPlan }: { code: Code; withPlan: boolean }) {
  const texts = useMessages().codesPage;
  const codeText = useCodeText();
  const planText = usePlanText()(code);
  return (
    <>
      <strong>{codeText(code)}</strong>
      {!code.works && ` · ${texts.resting}`}
      <CodeResult code={code} />
      {withPlan && planText !== '' && <Note>{planText}</Note>}
    </>
  );
}

/** Says nothing while it is not known. */
function CodeResult({ code: { discount_id, currency } }: { code: Code }) {
  const texts = useMessages().codesPage;
  const language = useLanguage();
  const { outcome } = useRead(RESULTS);
  if (outcome?.type !== 'ok') {
    return null;
  }
  const found = outcome.value.items.find((one) => one.discount_id === discount_id);
  if (found === undefined) {
    return <Note>{texts.unused}</Note>;
  }
  const { sales, new_clients, income, given } = found;
  const money = (amount: Cents) => moneyText(amount, currency, language);
  return (
    <Note>
      {[
        texts.sales(sales, sales.toLocaleString(language)),
        texts.newClients(new_clients, new_clients.toLocaleString(language)),
        texts.income(money(income)),
        texts.given(money(given)),
      ].join(' · ')}
    </Note>
  );
}

/** The words for the plan that a code is in. Nothing without one, or while it is not known. */
export function usePlanText(): (code: Code) => string {
  const { codesPage, marketingPage } = useMessages();
  const { outcome } = useRead('/api/v1/marketing/plans');
  return ({ plan_id: id }) => {
    if (id == null || outcome?.type !== 'ok') {
      return '';
    }
    const plan = outcome.value.items.find(({ plan_id }) => plan_id === id);
    return codesPage.inPlan(plan?.name ?? marketingPage.planGone);
  };
}

/** A code for a new link to bring along. */
export function CodeField() {
  const texts = useMessages().codesPage;
  const codeText = useCodeText();
  const codes = useWorkingCodes();
  return codes.length === 0 ? null : (
    <SelectField
      name="discount_id"
      label={texts.pick}
      hint={texts.brings}
      choices={[
        ['', texts.noCode],
        ...codes.map((code) => [code.discount_id, codeText(code)] as const),
      ]}
    />
  );
}
