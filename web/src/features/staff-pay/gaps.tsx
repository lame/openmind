import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { dateText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { List } from '../../ui/page.tsx';

type Gap = Schemas['PayGap'];

/** What has to happen before a statement can be released, with a way there. */
export function Gaps({
  gaps,
  studioId,
  personId,
}: {
  gaps: readonly Gap[];
  studioId: string;
  personId: string;
}) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const say = (gap: Gap): string => {
    switch (gap.type) {
      case 'not_over':
        return texts.gaps.not_over;
      case 'no_terms_for_session':
      case 'not_final':
        return texts.gaps[gap.type](gap.label, dateText(gap.day, language));
      case 'no_terms_for_hours':
      case 'hours_not_approved':
        return texts.gaps[gap.type](dateText(gap.monday, language));
    }
  };
  return (
    <List>
      {gaps.map((gap) => (
        <li key={say(gap)}>
          {say(gap)}{' '}
          {gap.type === 'hours_not_approved' && (
            <Link
              to="/hours"
              search={{ studio: studioId, view: 'card', day: gap.monday, person: personId }}
            >
              {texts.seeHours}
            </Link>
          )}
          {(gap.type === 'no_terms_for_session' || gap.type === 'no_terms_for_hours') && (
            <Link to="/staff-pay" search={{ studio: studioId, view: 'terms' }}>
              {texts.setTerms}
            </Link>
          )}
        </li>
      ))}
    </List>
  );
}
