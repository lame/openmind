import { useRef } from 'react';
import { daysText } from '../../domain/short-times.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { HourPerson } from '../../parts/whose-hours.ts';
import { Button } from '../../ui/page.tsx';
import type { CalendarPlace } from './place.ts';
import { SmallSelect, Steps } from './tools.tsx';
import style from './tools.module.css';

interface HoursToolsProps {
  readonly person: HourPerson;
  readonly people: readonly HourPerson[];
  readonly place: CalendarPlace;
  readonly day: string;
  readonly days: readonly string[];
  readonly isNarrow: boolean;
  readonly onGo: (change: Partial<CalendarPlace>) => void;
  readonly onPerson: (personId: string) => void;
  readonly onAdd: (opener: HTMLElement | undefined) => void;
  readonly onDone: () => void;
}

/** The line above the grid of free hours: whose they are, the days, and what can be done. */
export function HoursTools(props: HoursToolsProps) {
  const messages = useMessages();
  const { calendarPage: texts, rulesPage: rules } = messages;
  const language = useLanguage();
  const box = useRef<HTMLSpanElement>(null);
  const first = props.days[0] ?? props.day;
  const last = props.days.at(-1) ?? props.day;
  return (
    <div className={style['tools']}>
      <div className={style['first']}>
        <Steps
          view="week"
          day={props.day}
          isNarrow={props.isNarrow}
          texts={texts}
          onGo={props.onGo}
        />
        <h2 className={style['title']}>
          <span className={style['hoursName']}>{texts.hours.title}</span>{' '}
          {daysText(first, last, language)}
        </h2>
      </div>
      <span className={style['whose']}>
        {props.people.length > 1 ? (
          <SmallSelect
            label={rules.hoursOf}
            value={props.person.person_id}
            choices={props.people.map((one) => [one.person_id, fullName(one)] as const)}
            onPick={props.onPerson}
          />
        ) : (
          fullName(props.person)
        )}
      </span>
      <span className={style['gap']} />
      <span ref={box}>
        <Button
          onPress={() => {
            props.onAdd(box.current?.querySelector('button') ?? undefined);
          }}
        >
          {rules.addHours}
        </Button>
      </span>
      <Button quiet onPress={props.onDone}>
        {texts.hours.done}
      </Button>
    </div>
  );
}
