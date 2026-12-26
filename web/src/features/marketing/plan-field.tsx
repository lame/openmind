import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField } from '../../parts/form.tsx';
import type { Choice } from '../../ui/field.tsx';

/** To which plan something belongs. */
export function PlanField({
  chosen,
  isNew = false,
}: {
  chosen: string | null;
  /** Something new can't begin in a plan that was removed. What was there before may stay. */
  isNew?: boolean;
}) {
  const { outcome } = useRead('/api/v1/marketing/plans');
  if (outcome?.type !== 'ok') {
    // It keeps its plan while the others are not known.
    return <input type="hidden" name="plan_id" value={chosen ?? ''} />;
  }
  const plans = outcome.value.items.map(({ plan_id, name }) => [plan_id, name] as const);
  const isThere = plans.some(([id]) => id === chosen);
  return <PickPlan plans={plans} chosen={isThere || !isNew ? chosen : null} />;
}

function PickPlan({ plans, chosen }: { plans: readonly Choice[]; chosen: string | null }) {
  const texts = useMessages().marketingPage;
  const [picked, setPicked] = useState(chosen ?? '');
  const isGone = picked !== '' && !plans.some(([id]) => id === picked);
  if (plans.length === 0 && picked === '') {
    return null;
  }
  return (
    <SelectField
      name="plan_id"
      label={texts.belongsTo}
      value={picked}
      choices={[
        ['', texts.noPlan],
        ...plans,
        // Also one that was removed since it was picked, or the field would change by itself.
        ...(isGone ? [[picked, texts.planGone] as const] : []),
      ]}
      onPick={setPicked}
    />
  );
}
