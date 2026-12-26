import { clockText, timeText } from '../domain/days.ts';
import { useLanguage } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';

/** Times on the clock of a studio, which is named where the reader's own shows something else. */
export function useClock() {
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const named = (text: string, zone: string): string =>
    zone === timeZone ? text : `${text} (${zone.replaceAll('_', ' ')})`;
  return {
    /** Such as "Friday, January 8, 6:00 AM". */
    momentIn: (zone: string, moment: string): string =>
      named(clockText(zone, moment, language), zone),
    /** Such as "6:00 AM", for every week. */
    timeIn: (zone: string, time: string): string => named(timeText(time, language), zone),
  };
}
