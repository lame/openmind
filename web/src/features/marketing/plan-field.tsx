import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { SelectField } from '../../parts/form.tsx';

/** To which plan something belongs. */
export function PlanField({ chosen }: { chosen: string | null }) {
  const texts = useMessages().marketingPage;
  const { outcome } = useRead('/api/v1/marketing/plans');
  if (outcome?.type !== 'ok') {
    // It keeps its plan while the others are not known.
    return <input type="hidden" name="plan_id" value={chosen ?? ''} />;
  }
  const plans = outcome.value.items.map(({ plan_id, name }) => [plan_id, name] as const);
  const isGone = chosen !== null && !plans.some(([id]) => id === chosen);
  if (plans.length === 0 && !isGone) {
    return null;
  }
  return (
    <SelectField
      name="plan_id"
      label={texts.belongsTo}
      value={chosen ?? ''}
      choices={[
        ['', texts.noPlan],
        ...plans,
        ...(isGone ? [[chosen, texts.planGone] as const] : []),
      ]}
    />
  );
}
