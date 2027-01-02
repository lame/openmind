import { type RefObject, useLayoutEffect, useRef, useState } from 'react';
import {
  BYS,
  teachersOf,
  VIEWS,
  withTeacher,
  type By,
  type CalendarPlace,
  type View,
} from './place.ts';
import { dayBeside } from './shown-days.ts';
import { dayText } from '../../domain/days.ts';
import { daysText, shortDayText } from '../../domain/short-times.ts';
import { monthOf, monthText } from '../../domain/months.ts';
import { fullName } from '../../domain/names.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useMedia } from '../../parts/narrow.ts';
import { useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Button, StepTo } from '../../ui/page.tsx';
import { Opens } from '../../ui/fold-down.tsx';
import { shortNameOf } from './box-facts.tsx';
import type { StaffLine } from './columns.ts';
import { toneStyle } from './tone.ts';
import style from './tools.module.css';

interface ToolsProps {
  readonly studio: Studio;
  readonly studios: readonly Studio[];
  readonly place: CalendarPlace;
  readonly view: View;
  readonly day: string;
  readonly days: readonly string[];
  readonly today: string;
  readonly isNarrow: boolean;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly staff: readonly StaffLine[];
  readonly sessionDay?: string | undefined;
  readonly hoursPeople: readonly StaffLine[];
  readonly onGo: (change: Partial<CalendarPlace>) => void;
  readonly onPlan: (opener: HTMLElement | undefined) => void;
  readonly onHours: (personId: string) => void;
}

function useTooWide(ref: RefObject<HTMLDivElement | null>, measure: boolean): boolean {
  const [tooWide, setTooWide] = useState(false);
  const needed = useRef(0);
  useLayoutEffect(() => {
    if (!measure) {
      return undefined;
    }
    const line = ref.current;
    if (line === null) {
      return undefined;
    }
    const fit = () => {
      if (line.clientWidth > 0 && line.scrollWidth > line.clientWidth) {
        needed.current = line.scrollWidth;
        setTooWide(true);
        return;
      }
      if (tooWide && line.clientWidth >= needed.current) {
        setTooWide(false);
      }
    };
    fit();
    if (typeof ResizeObserver === 'undefined') {
      return undefined;
    }
    const sizes = new ResizeObserver(fit);
    sizes.observe(line);
    for (const child of line.children) {
      sizes.observe(child);
    }
    return () => {
      sizes.disconnect();
    };
  });
  return tooWide;
}

export function SmallSelect(input: {
  readonly label: string;
  readonly value: string;
  readonly choices: readonly (readonly [string, string])[];
  readonly onPick: (value: string) => void;
}) {
  return (
    <select
      className={style['select']}
      aria-label={input.label}
      value={input.value}
      onChange={(event) => {
        input.onPick(event.target.value);
      }}
    >
      {input.choices.map(([one, name]) => (
        <option key={one} value={one}>
          {name}
        </option>
      ))}
    </select>
  );
}

function headingOf(input: {
  readonly view: View;
  readonly day: string;
  readonly days: readonly string[];
  readonly language: string;
  readonly wide90: boolean;
  readonly texts: Messages['calendarPage'];
}): string {
  const { view, day, days, language, wide90, texts } = input;
  switch (view) {
    case 'day':
      return wide90 ? dayText(day, language) : shortDayText(day, language);
    case 'week':
      return daysText(days[0] ?? day, days.at(-1) ?? day, language);
    case 'month':
      return monthText(monthOf(day), language);
    case 'list':
      return texts.from(shortDayText(day, language));
  }
}

interface ViewsProps {
  readonly view: View;
  readonly isNarrow: boolean;
  readonly texts: Messages['calendarPage'];
  readonly hasHours: boolean;
  readonly onView: (value: string) => void;
}

/** What the picker of a phone has beside the views, where a button would need a third line. */
const HOURS = 'hours';

function ViewChoices({ view, isNarrow, texts, hasHours, onView }: ViewsProps) {
  if (isNarrow) {
    return (
      <SmallSelect
        label={texts.view}
        value={view}
        choices={[
          ['day', texts.views.day],
          ['week', texts.threeDays],
          ['month', texts.views.month],
          ['list', texts.views.list],
          ...(hasHours ? [[HOURS, texts.hours.open] as const] : []),
        ]}
        onPick={onView}
      />
    );
  }
  return (
    <div role="group" aria-label={texts.view} className={style['segmented']}>
      {VIEWS.map((one) => (
        <button
          key={one}
          type="button"
          aria-pressed={view === one}
          onClick={() => {
            onView(one);
          }}
        >
          {texts.views[one]}
        </button>
      ))}
    </div>
  );
}

interface FilterProps {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly place: CalendarPlace;
  readonly texts: Messages['calendarPage'];
  readonly onGo: (change: Partial<CalendarPlace>) => void;
}

function Filters(input: FilterProps) {
  const { place, texts, staff, studio, onGo } = input;
  const chosen = teachersOf(place);
  return (
    <>
      {staff.length > 0 && (
        <div role="group" aria-label={texts.teachers} className={style['teachers']}>
          {staff.map((one) => {
            const short = shortNameOf(one, staff);
            const full = fullName(one);
            const color =
              teacherColor(
                one.person_id,
                staff.map((other) => other.person_id),
              ) ?? 'var(--quiet)';
            const isOn = chosen.includes(one.person_id);
            return (
              <button
                key={one.person_id}
                type="button"
                className={style['teacher']}
                aria-pressed={isOn}
                aria-label={full !== short ? full : undefined}
                onClick={() => {
                  const next = withTeacher(place, one.person_id);
                  onGo({ teacher: next.teacher });
                }}
              >
                <span className={style['chip']} style={toneStyle(color)} aria-hidden="true" />
                {short}
              </button>
            );
          })}
        </div>
      )}
      {studio.rooms.length > 0 && (
        <SmallSelect
          label={texts.roomShown}
          value={place.room ?? ''}
          choices={[
            ['', texts.allRooms],
            ...studio.rooms.map((one) => [one.room_id, one.name] as const),
          ]}
          onPick={(value) => {
            onGo({ room: value === '' ? undefined : value });
          }}
        />
      )}
    </>
  );
}

function PlanButton({
  canEdit,
  mayBook,
  onPlan,
}: {
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly onPlan: (opener: HTMLElement | undefined) => void;
}) {
  const messages = useMessages();
  const box = useRef<HTMLSpanElement>(null);
  if (!canEdit && !mayBook) {
    return null;
  }
  const label = canEdit ? messages.schedulePage.plan : messages.deskPage.bookPrivate;
  return (
    <span ref={box}>
      <Button
        onPress={() => {
          onPlan(box.current?.querySelector('button') ?? undefined);
        }}
      >
        {label}
      </Button>
    </span>
  );
}

/** Whose hours come first: of the one teacher who is shown, else one's own. */
function useFirstWithHours(people: readonly StaffLine[], place: CalendarPlace): string | undefined {
  const me = useMe();
  const teachers = teachersOf(place);
  const only = teachers.length === 1 ? teachers[0] : undefined;
  return (
    people.find((one) => one.person_id === only) ??
    people.find((one) => one.person_id === me?.person_id) ??
    people[0]
  )?.person_id;
}

interface StepsProps {
  readonly view: View;
  readonly day: string;
  readonly isNarrow: boolean;
  readonly texts: Messages['calendarPage'];
  readonly onGo: (change: Partial<CalendarPlace>) => void;
}

export function Steps({ view, day, isNarrow, texts, onGo }: StepsProps) {
  const stepTexts = texts.steps[view === 'week' && isNarrow ? 'days' : view];
  const go = (by: 1 | -1) => {
    onGo({ day: dayBeside(view, day, by, isNarrow), session: undefined });
  };
  return (
    <>
      <StepTo
        to="before"
        said={stepTexts.before}
        onPress={() => {
          go(-1);
        }}
      />
      <Button
        quiet
        onPress={() => {
          onGo({ day: undefined, session: undefined });
        }}
      >
        {texts.today}
      </Button>
      <StepTo
        to="after"
        said={stepTexts.after}
        onPress={() => {
          go(1);
        }}
      />
    </>
  );
}

function ByChoice({
  by,
  texts,
  onPick,
}: {
  readonly by: By;
  readonly texts: Messages['calendarPage'];
  readonly onPick: (value: string) => void;
}) {
  return (
    <SmallSelect
      label={texts.by}
      value={by}
      choices={BYS.map((one) => [one, texts.bys[one]] as const)}
      onPick={onPick}
    />
  );
}

function StudioChoice({
  studio,
  studios,
  schedule,
  onGo,
}: {
  readonly studio: Studio;
  readonly studios: readonly Studio[];
  readonly schedule: Messages['schedulePage'];
  readonly onGo: (change: Partial<CalendarPlace>) => void;
}) {
  if (studios.length <= 1) {
    return null;
  }
  return (
    <SmallSelect
      label={schedule.studio}
      value={studio.studio_id}
      choices={studios.map((one) => [one.studio_id, one.name])}
      onPick={(id) => {
        onGo({ studio: id, teacher: undefined, room: undefined, session: undefined });
      }}
    />
  );
}

function FilterArea(
  input: FilterProps & {
    readonly folded: boolean;
    readonly label: string;
  },
) {
  const { folded, label, ...facts } = input;
  const hasFilters = facts.staff.length > 0 || facts.studio.rooms.length > 0;
  if (!hasFilters) {
    return null;
  }
  const filters = <Filters {...facts} />;
  return folded ? (
    <Opens label={label}>{filters}</Opens>
  ) : (
    <div className={style['filters']}>{filters}</div>
  );
}

function useFolding(ref: RefObject<HTMLDivElement | null>, wide90: boolean, view: View): boolean {
  const forced = !wide90 || view === 'day';
  const tooWide = useTooWide(ref, !forced);
  return forced || tooWide;
}

function filterLabelOf(place: CalendarPlace, texts: Messages['calendarPage']): string {
  const count = teachersOf(place).length + (place.room === undefined ? 0 : 1);
  return count === 0 ? texts.filter : texts.filterOn(count);
}

/** The line above the grid: where one is, what is shown and how it is narrowed. */
export function Tools(props: ToolsProps) {
  const messages = useMessages();
  const { calendarPage: texts, schedulePage: schedule } = messages;
  const language = useLanguage();
  const wide90 = useMedia('(min-width: 90rem)');
  const line = useRef<HTMLDivElement>(null);
  const folded = useFolding(line, wide90, props.view);
  const filterLabel = filterLabelOf(props.place, texts);
  const heading = headingOf({
    view: props.view,
    day: props.day,
    days: props.days,
    language,
    wide90,
    texts,
  });
  const firstHours = useFirstWithHours(props.hoursPeople, props.place);
  const toHours = () => {
    if (firstHours !== undefined) {
      props.onHours(firstHours);
    }
  };
  const onView = (value: string) => {
    if (value === HOURS) {
      toHours();
      return;
    }
    const view = VIEWS.find((one) => one === value);
    if (view !== undefined) {
      props.onGo({
        view,
        ...(props.sessionDay === undefined ? {} : { day: props.sessionDay }),
      });
    }
  };
  const by: By = BYS.find((one) => one === (props.place.by ?? 'teacher')) ?? 'teacher';
  const filterFacts: FilterProps = {
    studio: props.studio,
    staff: props.staff,
    place: props.place,
    texts,
    onGo: props.onGo,
  };
  return (
    <div ref={line} className={style['tools']}>
      <span className={style['calendar']} aria-hidden="true">
        {schedule.title}
      </span>
      <div className={style['first']}>
        <Steps
          view={props.view}
          day={props.day}
          isNarrow={props.isNarrow}
          texts={texts}
          onGo={props.onGo}
        />
        <h2 className={style['title']}>{heading}</h2>
      </div>
      <ViewChoices
        view={props.view}
        isNarrow={props.isNarrow}
        texts={texts}
        hasHours={firstHours !== undefined}
        onView={onView}
      />
      {props.view === 'day' && !props.isNarrow && (
        <ByChoice
          by={by}
          texts={texts}
          onPick={(value) => {
            const picked = BYS.find((one) => one === value);
            if (picked !== undefined) {
              props.onGo({ by: picked });
            }
          }}
        />
      )}
      <span className={style['gap']} />
      <StudioChoice
        studio={props.studio}
        studios={props.studios}
        schedule={schedule}
        onGo={props.onGo}
      />
      <FilterArea {...filterFacts} folded={folded} label={filterLabel} />
      {firstHours !== undefined && !props.isNarrow && (
        <Button quiet onPress={toHours}>
          {texts.hours.open}
        </Button>
      )}
      <PlanButton canEdit={props.canEdit} mayBook={props.mayBook} onPlan={props.onPlan} />
    </div>
  );
}
