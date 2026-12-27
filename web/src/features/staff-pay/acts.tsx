import { dayIn } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Facts, Note } from '../../ui/page.tsx';
import { useMoney } from './facts.ts';
import type { Sum } from './place.ts';

const WAYS = ['bank', 'payroll', 'check', 'cash'] as const;

interface Asked {
  readonly studioId: string;
  readonly currency: string;
  /** At least one. With one, the button names them for those who only hear it. */
  readonly people: readonly Sum[];
}

const payOf = (people: readonly Sum[]): number =>
  people.reduce((all, { to_pay }) => all + to_pay, 0);

/** Says once more what is about to be fixed for good. */
export function Release({ studioId, currency, day, people }: Asked & { day: string }) {
  const texts = useMessages().staffPayPage;
  const money = useMoney(currency);
  const [first] = people;
  const isOne = people.length === 1;
  const label = isOne ? texts.release : texts.releaseAll(people.length);
  const said = isOne ? texts.releaseOne(first?.person ?? '') : label;
  return (
    <OpenForm label={label} said={said} title={said}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/pay/release"
          submit={texts.release}
          read={() => ({
            studio_id: studioId,
            day,
            people: people.map(({ person_id, total }) => ({ person_id, total })),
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

export function MarkPaid({ studioId, currency, zone, people }: Asked & { zone: string }) {
  const texts = useMessages().staffPayPage;
  const money = useMoney(currency);
  const [first] = people;
  const isOne = people.length === 1;
  const label = isOne ? texts.markPaid : texts.markAllPaid(people.length);
  const said = isOne ? texts.markPaidOne(first?.person ?? '') : label;
  const today = dayIn(zone, usePlatform().now());
  return (
    <OpenForm label={label} said={said} title={said}>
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
