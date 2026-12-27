import { type ReactNode, useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useOffer } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { isForTeaching, type Kind, KINDS, misfitsOf, needsOf, termsOf } from './read-terms.ts';

/** Where the server says that the terms cannot be meant, every amount of them is marked. */
const AMOUNTS = [
  'base',
  'extra',
  'each',
  'least',
  'most',
  'rate',
  'costs',
  'member_visit',
  'yearly',
];

/** Says what someone is paid from a day on. */
export function TermsForm({
  studioId,
  personId,
  currency,
  today,
  onDone,
  cancel,
}: {
  studioId: string;
  personId: string;
  currency: string;
  today: string;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().staffPayPage;
  const { services, nameOf } = useOffer();
  const [kind, setKind] = useState<Kind>('per_session');
  return (
    <ActForm
      path="/api/v1/pay/terms/agree"
      needs={() => needsOf(kind)}
      misfits={(typed) => misfitsOf(kind, typed, currency)}
      marks={{ terms: AMOUNTS }}
      read={(typed) => ({
        studio_id: studioId,
        person_id: personId,
        service_id: isForTeaching(kind) ? typed.maybe('service_id') : null,
        terms: termsOf(kind, typed, currency),
        from: typed.text('from'),
      })}
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="kind"
        label={texts.kind}
        choices={KINDS.map((one) => [one, texts.kinds[one]])}
        onPick={(picked) => {
          setKind(KINDS.find((one) => one === picked) ?? 'per_session');
        }}
      />
      {/* What was typed for one way to pay means something else in another. */}
      <AmountFields key={kind} kind={kind} currency={currency} />
      {isForTeaching(kind) && (
        <SelectField
          name="service_id"
          label={texts.forService}
          choices={[
            ['', texts.everyService],
            ...services.map(({ service_id }) => [service_id, nameOf(service_id)] as const),
          ]}
        />
      )}
      <TextField name="from" type="date" label={texts.from} hint={texts.fromHint} value={today} />
    </ActForm>
  );
}

function AmountFields({ kind, currency }: { kind: Kind; currency: string }) {
  const texts = useMessages().staffPayPage.fields;
  switch (kind) {
    case 'per_session':
      return (
        <>
          <TextField name="base" label={texts.base(currency)} />
          <TextField name="above" inputMode="numeric" label={texts.above} hint={texts.aboveHint} />
          <TextField name="extra" label={texts.extra(currency)} />
          <Who />
        </>
      );
    case 'per_person':
      return (
        <>
          <TextField name="each" label={texts.each(currency)} />
          <TextField name="least" label={texts.least(currency)} hint={texts.none} />
          <TextField name="most" label={texts.most(currency)} hint={texts.optional} />
          <Who />
        </>
      );
    case 'per_taught_hour':
      return (
        <>
          <TextField name="rate" label={texts.hour(currency)} />
          <Who />
        </>
      );
    case 'share':
      return <ShareFields currency={currency} />;
    case 'hourly':
      return <TextField name="rate" label={texts.hour(currency)} />;
    case 'salary':
      return <TextField name="yearly" label={texts.yearly(currency)} />;
    case 'not_paid_here':
      return null;
  }
}

function ShareFields({ currency }: { currency: string }) {
  const texts = useMessages().staffPayPage.fields;
  return (
    <>
      <TextField name="share" label={texts.share} />
      <TextField name="member_visit" label={texts.member(currency)} hint={texts.memberHint} />
      <TextField name="fees" label={texts.fees} hint={texts.none} />
      <TextField name="costs" label={texts.costs(currency)} hint={texts.none} />
      <TextField name="least" label={texts.least(currency)} hint={texts.none} />
    </>
  );
}

function Who() {
  const { who, whoCounts } = useMessages().staffPayPage;
  return (
    <ChoicesField
      name="who"
      kind="one"
      label={who}
      chosen={['came']}
      choices={[
        ['came', whoCounts.came],
        ['had_a_place', whoCounts.had_a_place],
      ]}
    />
  );
}
