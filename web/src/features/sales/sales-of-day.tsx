import { useRead } from '../../api/hooks.ts';
import { dayText, later } from '../../domain/days.ts';
import { useMessages, useLanguage } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Button, Row, Section, Stack } from '../../ui/page.tsx';
import { Sums } from './day-sums.tsx';
import { PagedSales } from './paged-sales.tsx';

/** One day: what it brought in, and each of its sales. */
export function SalesOfDay({
  studioId,
  day,
  today,
  below,
  onDay,
  onBelow,
}: {
  studioId: string;
  day: string;
  today: string;
  below: number | undefined;
  onDay: (day: string) => void;
  onBelow: (below: number | undefined) => void;
}) {
  const texts = useMessages().salesPage;
  const reading = useRead('/api/v1/desk/sales/days', { studio_id: studioId, from: day, to: day });
  const go = (days: number) => () => {
    onDay(later(day, days));
  };
  return (
    <Section title={dayText(day, useLanguage())}>
      <Stack>
        <Row>
          <Button quiet onPress={go(-1)}>
            {texts.dayBefore}
          </Button>
          {day < today && (
            <Button quiet onPress={go(1)}>
              {texts.dayAfter}
            </Button>
          )}
        </Row>
        <Shown isQuiet reading={reading}>
          {({ items }) => <Sums days={items} />}
        </Shown>
      </Stack>
      <PagedSales
        reading={useRead('/api/v1/desk/sales', {
          studio_id: studioId,
          on: day,
          ...(below !== undefined && { below }),
        })}
        nothing={texts.nothingOnDay}
        below={below}
        onBelow={onBelow}
      />
    </Section>
  );
}
