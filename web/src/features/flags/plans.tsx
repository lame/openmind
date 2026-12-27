import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { can, type Me, useMe } from '../../parts/me.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import type { FlagStep, Place } from './steps-form.tsx';
import type { Flag } from './values.ts';
import { clauseText, useWords } from './words.ts';

type Plan = Schemas['FlagPlanInfo'];

/** One step in words, such as "Add a rule: members, On". */
function useStepText(flag: Flag): (step: FlagStep) => string {
  const { texts, name, serveText } = useWords(flag, 'steps');
  const about = (step: FlagStep): string => {
    if ('variation' in step) {
      return name(step.variation);
    }
    if ('serve' in step) {
      return serveText(step.serve);
    }
    if ('rule' in step) {
      const asks = step.rule.all.map((clause) => clauseText(clause, texts)).join(texts.and);
      return `${asks || texts.always}: ${serveText(step.rule.serve)}`;
    }
    if ('chosen' in step) {
      return `${step.chosen.kind} ${step.chosen.key}: ${name(step.chosen.variation)}`;
    }
    if ('needs' in step) {
      return step.needs.map((need) => `${need.flag} = ${need.variation}`).join(', ');
    }
    return step.type === 'unchoose' ? `${step.kind} ${step.key}` : '';
  };
  return (step) => [texts.proposed.kinds[step.type], about(step)].filter(Boolean).join(': ');
}

const waits = ({ state }: Plan): boolean => state === 'asked' || state === 'planned';
const mayApprove = (me: Me | null | undefined, plan: Plan, flag: Flag): boolean =>
  plan.state === 'asked' &&
  can(me, 'marketing.approve') &&
  !(flag.two_people && plan.made_by === me?.person_id);

/** Changes that wait for their time or for someone's yes, and what became of the last ones. */
export function Plans({ place }: { place: Place }) {
  const { flag, environment } = place;
  const texts = useMessages().flagsPage;
  const { outcome } = useRead('/api/v1/flags/plans', { key: flag.key });
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  const here = all.filter((plan) => plan.environment === environment);
  const shown = [...here.filter(waits), ...here.filter((plan) => !waits(plan)).slice(0, 3)];
  if (shown.length === 0) {
    return null;
  }
  return (
    <Section title={texts.planned}>
      <List>
        {shown.map((plan) => (
          <Item key={plan.flag_plan_id} actions={<PlanActions plan={plan} flag={flag} />}>
            <PlanWords plan={plan} flag={flag} />
          </Item>
        ))}
      </List>
    </Section>
  );
}

function PlanWords({ plan, flag }: { plan: Plan; flag: Flag }) {
  const { texts, moment } = useWords(flag);
  const stepText = useStepText(flag);
  const { state, at, note, made_by_name, decided_by_name } = plan;
  return (
    <>
      {plan.steps.map((step) => (
        <p key={JSON.stringify(step)}>{stepText(step)}</p>
      ))}
      <Note>
        {[
          texts.planStates[state],
          typeof at === 'string' ? moment(at) : texts.onceApproved,
          texts.madeBy(made_by_name),
          typeof decided_by_name === 'string' ? texts.decidedBy(decided_by_name) : '',
        ]
          .filter(Boolean)
          .join(' · ')}
      </Note>
      {note !== '' && <p>{note}</p>}
    </>
  );
}

function PlanActions({ plan, flag }: { plan: Plan; flag: Flag }) {
  const texts = useMessages().flagsPage;
  const me = useMe();
  const { flag_plan_id } = plan;
  const mayCancel =
    can(me, 'marketing.approve') ||
    (plan.environment === 'test' && can(me, 'marketing.edit')) ||
    (plan.state === 'asked' && plan.made_by === me?.person_id);
  return (
    <>
      {mayApprove(me, plan, flag) && (
        <ActButton path="/api/v1/flags/plans/approve" input={{ flag_plan_id }}>
          {texts.approve}
        </ActButton>
      )}
      {waits(plan) && mayCancel && (
        <ActButton path="/api/v1/flags/plans/cancel" input={{ flag_plan_id }}>
          {texts.cancelPlan}
        </ActButton>
      )}
    </>
  );
}
