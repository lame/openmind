import type { Schemas } from '../../api/client.ts';
import { lengthText } from '../../domain/hours.ts';
import { useMessages } from '../../i18n/context.ts';

export const sumOf = (parts: readonly { readonly minutes: number }[]): number =>
  parts.reduce((sum, { minutes }) => sum + minutes, 0);

/** Whether a week is longer than the longest one should be. */
export const isOver = ({ most_minutes }: Schemas['HourLimits'], minutes: number): boolean =>
  most_minutes != null && minutes > most_minutes;

/** What a week should be, as someone said it. Nothing where nobody did. */
export function useLimits(): (limits: Schemas['HourLimits']) => string {
  const texts = useMessages().timePage;
  return ({ usual_minutes, most_minutes }) =>
    [
      usual_minutes == null ? '' : texts.usually(lengthText(usual_minutes)),
      most_minutes == null ? '' : texts.atMost(lengthText(most_minutes)),
    ]
      .filter((one) => one !== '')
      .join(' · ');
}
