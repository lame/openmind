import { dateText, later } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Button, Row } from '../../ui/page.tsx';
import type { Around } from './place.ts';

/** Which week it is, and the way to the others. */
export function WeekSteps({
  monday,
  today,
  go,
}: Pick<Around, 'go'> & { monday: string; today: string }) {
  const { timePage: texts, schedulePage } = useMessages();
  const language = useLanguage();
  const to = (day: string | undefined) => () => {
    go({ day });
  };
  return (
    <>
      <h2>{texts.week(dateText(monday, language))}</h2>
      <Row>
        <Button quiet onPress={to(later(monday, -7))}>
          {schedulePage.earlier}
        </Button>
        <Button quiet onPress={to(undefined)}>
          {schedulePage.today}
        </Button>
        {later(monday, 7) <= today && (
          <Button quiet onPress={to(later(monday, 7))}>
            {schedulePage.later}
          </Button>
        )}
      </Row>
    </>
  );
}
