import { useRead } from '../../api/hooks.ts';
import { dateText, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useOptionNames } from './options.ts';

/** Private sessions at the same time each week. Not shown to those who have none. */
export function StandingOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const nameOf = useOptionNames();
  const { outcome } = useRead('/api/v1/me/standing-times', { person_id: person });
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  return items.length === 0 ? null : (
    <Section title={texts.standing}>
      <List>
        {items.map((one) => {
          const weekday = texts.every[one.weekday];
          const day = one.every_weeks === 1 ? weekday : texts.everyWeeks(weekday, one.every_weeks);
          return (
            <Item key={one.standing_id}>
              {nameOf(one)}
              <Note>
                {texts.at(day, timeText(one.time, language))}
                {one.until != null && ` · ${texts.until(dateText(one.until, language))}`}
              </Note>
            </Item>
          );
        })}
      </List>
      <Note>{texts.standingWhy}</Note>
    </Section>
  );
}
