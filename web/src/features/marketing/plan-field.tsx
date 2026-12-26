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
  return <PickPlan plans={plans} chosen={chosen ?? ''} isNew={isNew} />;
}

function PickPlan({
  plans,
  chosen,
  isNew,
}: {
  plans: readonly Choice[];
  chosen: string;
  isNew: boolean;
}) {
  const texts = useMessages().marketingPage;
  const [picked, setPicked] = useState<string>();
  const isGone = (id: string) => id !== '' && !plans.some(([one]) => one === id);
  const first = isNew && isGone(chosen) ? '' : chosen;
  const now = picked ?? first;
  if (plans.length === 0 && now === '') {
    return null;
  }
  return (
    <SelectField
      // Another start is another field, as long as the person has not picked.
      key={first}
      name="plan_id"
      label={texts.belongsTo}
      value={now}
      choices={[
        ['', texts.noPlan],
        ...plans,
        // Also one that was removed since it was picked, or the field would change by itself.
        ...(isGone(now) ? [[now, texts.planGone] as const] : []),
      ]}
      onPick={setPicked}
    />
  );
}
