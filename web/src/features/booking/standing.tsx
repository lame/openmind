import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useClock } from '../../parts/clock.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useOptionNames } from '../../parts/option-names.ts';

/** Private sessions at the same time each week. Not shown to those who have none. */
export function StandingOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const nameOf = useOptionNames();
  const { timeIn } = useClock();
  return (
    <Shown isQuiet reading={useRead('/api/v1/me/standing-times', { person_id: person })}>
      {({ items }) =>
        items.length > 0 && (
          <Section title={texts.standing}>
            <List>
              {items.map((one) => {
                const weekday = texts.every[one.weekday];
                const day =
                  one.every_weeks === 1 ? weekday : texts.everyWeeks(weekday, one.every_weeks);
                return (
                  <Item key={one.standing_id}>
                    {nameOf(one)}
                    <Note>
                      {texts.at(day, timeIn(one.time_zone, one.time))}
                      {one.until != null && ` · ${texts.until(dateText(one.until, language))}`}
                    </Note>
                  </Item>
                );
              })}
            </List>
            <Note>{texts.standingWhy}</Note>
          </Section>
        )
      }
    </Shown>
  );
}
