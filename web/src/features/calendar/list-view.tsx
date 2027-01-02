import { dayText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { useBoxFacts } from './box-facts.tsx';
import { byTime, type Session, shownSessions } from './columns.ts';
import type { CalendarPlace } from './place.ts';
import { teachersOf } from './place.ts';
import { SessionBox } from './session-box.tsx';
import style from './list-view.module.css';

interface ListViewProps {
  readonly studio: Studio;
  readonly place: CalendarPlace;
  readonly days: readonly string[];
  readonly sessions: readonly Session[];
  readonly today: string;
  readonly isBusy: boolean;
  readonly onOpen: (id: string) => void;
}

/** Seven days in a row, one under the other, with all of each session in words. */
export function ListView(props: ListViewProps) {
  const messages = useMessages();
  const language = useLanguage();
  const factsOf = useBoxFacts(props.studio);
  if (props.isBusy) {
    return <div className={style['box']} aria-busy="true" />;
  }
  const shown = shownSessions(props.sessions, teachersOf(props.place), props.place.room);
  return (
    <div className={style['box']}>
      {props.days.map((day) => {
        const own = shown.filter((one) => one.when.day === day).sort(byTime);
        const title =
          day === props.today
            ? `${messages.calendarPage.today}, ${dayText(day, language)}`
            : dayText(day, language);
        return (
          <section key={day} className={style['day']} aria-label={title}>
            <h3>{title}</h3>
            {own.length === 0 ? (
              <p className={style['empty']}>{messages.schedulePage.nothingDay}</p>
            ) : (
              <ul role="list">
                {own.map((session) => (
                  <li key={session.session_id}>
                    <SessionBox
                      session={session}
                      facts={factsOf(session)}
                      isOpen={props.place.session === session.session_id}
                      onOpen={props.onOpen}
                      layout="wide"
                    />
                  </li>
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </div>
  );
}
