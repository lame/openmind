import type { ReactNode } from 'react';
import { useRead } from '../../api/hooks.ts';
import { negated, ZERO } from '../../domain/cents.ts';
import { amountOf } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';

interface Facts {
  readonly studioId: string;
  readonly currency: string;
  readonly day: string;
}

/** Something a person adds to what is owed, or takes off. */
export function AddExtra({ personId, ...facts }: Facts & { personId: string }) {
  const texts = useMessages().staffPayPage;
  return (
    <OpenForm label={texts.addExtra}>
      {(close, cancel) => (
        <ExtraForm {...facts} whose={() => personId} onDone={close} cancel={cancel} />
      )}
    </OpenForm>
  );
}

/** The same for anyone who works there, who may have nothing else in the period. */
export function AddForSomeone({ studioId, day }: Pick<Facts, 'studioId' | 'day'>) {
  const texts = useMessages().staffPayPage;
  return (
    <OpenForm label={texts.extraFor}>
      {(close, cancel) => (
        <ForSomeone studioId={studioId} day={day} onDone={close} cancel={cancel} />
      )}
    </OpenForm>
  );
}

interface Asked {
  readonly onDone: () => void;
  readonly cancel: ReactNode;
}

function ForSomeone({ studioId, ...asked }: Asked & Pick<Facts, 'studioId' | 'day'>) {
  const texts = useMessages().staffPayPage;
  return (
    <Shown reading={useRead('/api/v1/pay/terms', { studio_id: studioId })}>
      {({ items, currency }) => (
        <ExtraForm
          {...asked}
          studioId={studioId}
          currency={currency}
          whose={(typed) => typed.text('person_id')}
        >
          <SelectField
            name="person_id"
            label={texts.extraWho}
            choices={items
              .filter(({ may_change }) => may_change)
              .map(({ person_id, person }) => [person_id, person])}
          />
        </ExtraForm>
      )}
    </Shown>
  );
}

function ExtraForm({
  studioId,
  currency,
  day,
  whose,
  onDone,
  cancel,
  children,
}: Facts & Asked & { whose: (typed: Typed) => string; children?: ReactNode }) {
  const texts = useMessages().staffPayPage;
  return (
    <ActForm
      path="/api/v1/pay/extras/add"
      needs={() => ['label', 'amount', 'day']}
      misfits={(typed) => (amountOf(typed.text('amount'), currency) === null ? ['amount'] : [])}
      read={(typed) => {
        const amount = amountOf(typed.text('amount'), currency) ?? ZERO;
        return {
          studio_id: studioId,
          person_id: whose(typed),
          day: typed.text('day'),
          label: typed.text('label'),
          amount: typed.text('way') === 'less' ? negated(amount) : amount,
        };
      }}
      onDone={onDone}
      more={cancel}
    >
      {children}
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
      <TextField name="day" type="date" label={texts.day} hint={texts.extraDayHint} value={day} />
    </ActForm>
  );
}
