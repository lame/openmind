import type { ReactNode } from 'react';
import { dayIn, dayText, later, weekOf } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { type Platform, usePlatform } from '../platform/platform.ts';
import { Select } from '../ui/field.tsx';
import { Button, Note } from '../ui/page.tsx';
import { type Card, type ListFrom, Week } from '../ui/week.tsx';

/** What the address says: which studio, and any day of the week to show. */
export interface Place {
  readonly studio?: string | undefined;
  readonly day?: string | undefined;
}

interface Named {
  readonly studio_id: string;
  readonly name: string;
  readonly time_zone: string;
}

/** The studio and the week of an address. Without them, the first studio and this week. */
export function weekAt<T extends Named>(
  studios: readonly T[],
  place: Place,
  { now, timeZone }: Pick<Platform, 'now' | 'timeZone'>,
) {
  const studio = studios.find((one) => one.studio_id === place.studio) ?? studios[0];
  const today = dayIn(studio?.time_zone ?? timeZone, now());
  return { studio, today, days: weekOf(place.day ?? today) };
}

export const useWeek = <T extends Named>(studios: readonly T[], place: Place) =>
  weekAt(studios, place, usePlatform());

/** Goes a week back or on. Without a day, to this week. */
export function WeekSteps({
  first,
  isNow = false,
  onGo,
  children,
}: {
  /** The first day that is shown. */
  first: string;
  /** It is this week already, so there is no need for a way to it. */
  isNow?: boolean;
  onGo: (day: string | undefined) => void;
  children?: ReactNode;
}) {
  const texts = useMessages().schedulePage;
  const go = (day: string | undefined) => () => {
    onGo(day);
  };
  return (
    <>
      <Button quiet onPress={go(later(first, -7))}>
        {texts.earlier}
      </Button>
      {!isNow && (
        <Button quiet onPress={go(undefined)}>
          {texts.today}
        </Button>
      )}
      <Button quiet onPress={go(later(first, 7))}>
        {texts.later}
      </Button>
      {children}
    </>
  );
}

/** For a list on a phone: what is over is not what someone opens it for. */
function useListFrom(today: string | undefined, days: readonly string[]): ListFrom | undefined {
  const texts = useMessages().schedulePage;
  return today !== undefined && days.slice(0, 7).includes(today)
    ? { day: today, title: texts.fromToday, showEarlier: texts.earlierDays }
    : undefined;
}

export function StudioWeek({
  studios,
  studio,
  days,
  cards,
  pending,
  onGo,
  actions,
  isOffice = false,
  today,
}: {
  studios: readonly Named[];
  studio: Named;
  days: readonly string[];
  cards: readonly Card[];
  /** Stands in for the days until they are read, so the buttons stay where they are. */
  pending: ReactNode;
  onGo: (place: Place) => void;
  actions?: ReactNode;
  /** Shows every day, side by side where there is room. */
  isOffice?: boolean;
  /** When it is in the week, a list on a phone begins with it. */
  today?: string | undefined;
}) {
  const texts = useMessages().schedulePage;
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const monday = days[0] ?? '';
  const list = useListFrom(today, days);
  return (
    <>
      {studios.length > 1 && (
        <Select
          name="studio"
          label={texts.studio}
          value={studio.studio_id}
          choices={studios.map((one) => [one.studio_id, one.name])}
          onPick={(id) => {
            onGo({ studio: id, day: monday });
          }}
        />
      )}
      {studio.time_zone !== timeZone && <Note>{texts.clock(studio.time_zone)}</Note>}
      <Week
        title={texts.weekOf(dayText(monday, language))}
        days={days.map((day) => [day, dayText(day, language)])}
        cards={cards}
        pending={pending}
        wide={isOffice}
        list={list}
        {...(isOffice ? { empty: texts.nothingDay } : {})}
        controls={
          <WeekSteps
            first={monday}
            isNow={list !== undefined}
            onGo={(day) => {
              onGo({ studio: studio.studio_id, day });
            }}
          >
            {actions}
          </WeekSteps>
        }
      />
      {!isOffice && pending === null && cards.length === 0 && <p>{texts.nothing}</p>}
    </>
  );
}
