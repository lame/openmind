import { dayIn, later } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { Form, TextField } from '../../parts/form.tsx';
import { found } from '../../parts/use-rules.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Select } from '../../ui/field.tsx';
import { Row } from '../../ui/page.tsx';
import { type Days, PERIODS, type ReportsPlace } from './place.ts';

/** Which days the report is about. */
export function PeriodChoice({
  place: { period = '30' },
  days,
  onPick,
}: {
  place: ReportsPlace;
  days: Days;
  onPick: (chosen: Pick<ReportsPlace, 'period' | 'from' | 'until'>) => void;
}) {
  const texts = useMessages().reportsPage;
  return (
    <>
      <Select
        key={period}
        name="period"
        label={texts.period}
        value={period}
        choices={PERIODS.map((one) => [one, texts.periods[one]])}
        onPick={(picked) => {
          const chosen = PERIODS.find((one) => one === picked);
          // Days of one's own begin with those that are on the screen.
          onPick({ period: chosen, ...(chosen === 'own' && days) });
        }}
      />
      {period === 'own' && (
        <OwnDays key={`${days.from} ${days.until}`} days={days} onPick={onPick} />
      )}
    </>
  );
}

const canBe = ({ from, until }: Days, today: string): boolean =>
  from <= until && until <= later(from, 365) && from <= today;

function OwnDays({ days, onPick }: { days: Days; onPick: (chosen: ReportsPlace) => void }) {
  const texts = useMessages().reportsPage;
  const { now, timeZone } = usePlatform();
  const read = (typed: Typed) => ({ from: typed.text('from'), until: typed.text('until') });
  return (
    <Form
      acting={{ busy: false, failure: undefined }}
      submit={texts.show}
      needs={() => ['from', 'until']}
      // Said at the last day, because whoever changes the first one often goes on to that.
      check={(typed) =>
        canBe(read(typed), dayIn(timeZone, now()))
          ? []
          : [found('until', 'wrong_form', texts.wrongDays)]
      }
      onSend={(typed) => {
        onPick({ period: 'own', ...read(typed) });
      }}
    >
      <Row>
        <TextField name="from" type="date" label={texts.from} value={days.from} />
        <TextField name="until" type="date" label={texts.until} value={days.until} />
      </Row>
    </Form>
  );
}
