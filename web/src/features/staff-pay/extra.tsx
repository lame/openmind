import { amountOf } from '../../domain/money.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, TextField } from '../../parts/form.tsx';

/** Something a person adds to what is owed, or takes off. */
export function AddExtra({
  studioId,
  personId,
  currency,
  day,
}: {
  studioId: string;
  personId: string;
  currency: string;
  day: string;
}) {
  const texts = useMessages().staffPayPage;
  return (
    <OpenForm label={texts.addExtra}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/pay/extras/add"
          needs={() => ['label', 'amount', 'day']}
          misfits={(typed) => (amountOf(typed.text('amount'), currency) === null ? ['amount'] : [])}
          read={(typed) => {
            const amount = amountOf(typed.text('amount'), currency) ?? 0;
            return {
              studio_id: studioId,
              person_id: personId,
              day: typed.text('day'),
              label: typed.text('label'),
              amount: typed.text('way') === 'less' ? -amount : amount,
            };
          }}
          onDone={close}
          more={cancel}
        >
          <TextField name="label" label={texts.extraWhat} hint={texts.extraWhatHint} />
          <ChoicesField
            name="way"
            kind="one"
            label={texts.extraWay}
            chosen={['add']}
            choices={[
              ['add', texts.extraWays.add],
              ['less', texts.extraWays.less],
            ]}
          />
          <TextField name="amount" label={`${texts.amount}, ${currency}`} />
          <TextField
            name="day"
            type="date"
            label={texts.day}
            hint={texts.extraDayHint}
            value={day}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
