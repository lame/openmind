import type { Schemas } from '../../api/client.ts';
import { hoursText } from '../../domain/hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';

export const sumOf = (parts: readonly { readonly minutes: number }[]): number =>
  parts.reduce((sum, { minutes }) => sum + minutes, 0);

/** Such as "1.75 h". */
export function useHours(): (minutes: number) => string {
  const texts = useMessages().timePage;
  const language = useLanguage();
  return (minutes) => texts.hours(hoursText(minutes, language));
}

/** Whether a week is longer than the longest one should be. */
export const isOver = ({ most_minutes }: Schemas['HourLimits'], minutes: number): boolean =>
  most_minutes != null && minutes > most_minutes;

/** What a week should be, as someone said it. Nothing where nobody did. */
export function useLimits(): (limits: Schemas['HourLimits']) => string {
  const texts = useMessages().timePage;
  const hours = useHours();
  return ({ usual_minutes, most_minutes }) =>
    [
      usual_minutes == null ? '' : texts.usually(hours(usual_minutes)),
      most_minutes == null ? '' : texts.atMost(hours(most_minutes)),
    ]
      .filter((one) => one !== '')
      .join(' · ');
}
