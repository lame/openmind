import { type SubmitEvent, useState } from 'react';
import { dayIn, later } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { usePlatform } from '../../platform/platform.ts';
import { Input, Select } from '../../ui/field.tsx';
import { Button, Row } from '../../ui/page.tsx';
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
  const [isWrong, setIsWrong] = useState(false);
  const show = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const typed = new FormData(form);
    const day = (name: string): string => {
      const value = typed.get(name);
      return typeof value === 'string' ? value : '';
    };
    const chosen = { from: day('from'), until: day('until') };
    const isRight =
      chosen.from !== '' && chosen.until !== '' && canBe(chosen, dayIn(timeZone, now()));
    setIsWrong(!isRight);
    if (isRight) {
      onPick({ period: 'own', ...chosen });
    } else {
      form.querySelector<HTMLInputElement>('[name="from"]')?.focus();
    }
  };
  return (
    <form noValidate onSubmit={show}>
      <Row>
        <Input
          name="from"
          type="date"
          label={texts.from}
          value={days.from}
          wrong={isWrong ? texts.wrongDays : undefined}
        />
        <Input name="until" type="date" label={texts.until} value={days.until} />
        <Button>{texts.show}</Button>
      </Row>
    </form>
  );
}
