import { type Cents, sumOf } from '../../domain/cents.ts';
import { dayIn } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Facts, Note } from '../../ui/page.tsx';
import { useMoney } from './facts.ts';
import type { Sum } from './place.ts';

const WAYS = ['bank', 'payroll', 'check', 'cash'] as const;

type ToPay = Pick<Sum, 'person_id' | 'person' | 'to_pay'>;

interface Asked {
  readonly studioId: string;
  readonly currency: string;
}

const payOf = (people: readonly ToPay[]): Cents => sumOf(people.map(({ to_pay }) => to_pay));

/** Says once more what is about to be fixed for good. */
export function Release({
  studioId,
  currency,
  day,
  people,
}: Asked & { day: string; people: readonly Sum[] }) {
  const texts = useMessages().staffPayPage;
  const money = useMoney(currency);
  const [first] = people;
  const label =
    people.length === 1 ? texts.releaseOne(first?.person ?? '') : texts.releaseAll(people.length);
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/pay/release"
          submit={texts.release}
          read={() => ({
            studio_id: studioId,
            day,
            people: people.map(({ person_id, total, to_pay }) => ({ person_id, total, to_pay })),
          })}
          onDone={close}
          more={cancel}
        >
          <Facts facts={[[texts.pay, money(payOf(people))]]} />
          <Note>{texts.releaseWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

export function MarkPaid({
  studioId,
  currency,
  zone,
  people,
}: Asked & {
  zone: string;
  people: readonly (ToPay & { readonly statement_id?: string | null })[];
}) {
  const texts = useMessages().staffPayPage;
  const money = useMoney(currency);
  const [first] = people;
  const label =
    people.length === 1 ? texts.markPaidOne(first?.person ?? '') : texts.markAllPaid(people.length);
  const today = dayIn(zone, usePlatform().now());
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/pay/mark-paid"
          submit={texts.markPaid}
          needs={() => ['on']}
          read={(typed) => ({
            studio_id: studioId,
            statement_ids: people.flatMap(({ statement_id }) => statement_id ?? []),
            paid: {
              on: typed.text('on'),
              how: WAYS.find((one) => one === typed.text('how')) ?? 'bank',
            },
          })}
          marks={{ paid: ['on'] }}
          onDone={close}
          more={cancel}
        >
          <Facts facts={[[texts.pay, money(payOf(people))]]} />
          <SelectField
            name="how"
            label={texts.how}
            choices={WAYS.map((one) => [one, texts.ways[one]])}
          />
          <TextField name="on" type="date" label={texts.paidOn} value={today} />
          <Note>{texts.markPaidWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}
