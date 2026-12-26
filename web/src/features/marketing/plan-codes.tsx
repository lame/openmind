import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { type Code, CodeRows, SET_PLAN, useCodeText, usePlanText } from './codes.tsx';

/** The discount codes of a plan, and a way to add one. */
export function PlanCodes({ planId }: { planId: string }) {
  const texts = useMessages().codesPage;
  const isHere = ({ plan_id }: Code) => plan_id === planId;
  return (
    <Section title={texts.ofPlan}>
      <CodeRows isShown={isHere} empty={texts.noneOfPlan}>
        {(codes) => <AddCode planId={planId} others={codes.filter((code) => !isHere(code))} />}
      </CodeRows>
    </Section>
  );
}

function AddCode({ planId, others }: { planId: string; others: readonly Code[] }) {
  const texts = useMessages().codesPage;
  const codeText = useCodeText();
  const planText = usePlanText();
  // One of another plan leaves that plan, so it says so.
  const labelOf = (code: Code) =>
    [codeText(code), planText(code), code.works ? '' : texts.resting]
      .filter((part) => part !== '')
      .join(' · ');
  if (others.length === 0) {
    return <Note>{texts.allTaken}</Note>;
  }
  return (
    <OpenForm label={texts.add}>
      {(close, cancel) => (
        <ActForm
          path={SET_PLAN}
          needs={() => ['discount_id']}
          read={(typed) => ({ discount_id: typed.text('discount_id'), plan_id: planId })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.toPlanMeans}</Note>
          <SelectField
            name="discount_id"
            label={texts.pick}
            choices={[
              ['', texts.noCode],
              ...others.map((code) => [code.discount_id, labelOf(code)] as const),
            ]}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
