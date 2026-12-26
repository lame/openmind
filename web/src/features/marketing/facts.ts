import type { Schemas } from '../../api/client.ts';
import { type Reading, useRead } from '../../api/hooks.ts';
import { dayIn, dayText, onClock, timeText, weekOf } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { fill } from '../../i18n/fill.ts';
import { NETWORKS } from '../../i18n/texts/marketing.ts';
import { canFor, type Me } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';

export type Post = Schemas['PostInfo'];
export type Channel = Schemas['ChannelInfo'];
export type Media = Schemas['MediaInfo'];
export type Deed = 'change' | 'ask' | 'approve' | 'back' | 'move' | 'posted' | 'cancel';

export const channelName = ({ network, name }: Channel): string => `${NETWORKS[network]} · ${name}`;

export const known = <T>({ outcome }: Reading<T>): T | undefined =>
  outcome?.type === 'ok' ? outcome.value : undefined;

export const useCalendar = (days: readonly string[]) =>
  useRead('/api/v1/marketing/calendar', { first_day: days[0] ?? '', last_day: days[6] ?? '' });

/** The clock of the company, once it is known. The week of today says it. */
export function useClock(): string | undefined {
  const { now, timeZone } = usePlatform();
  return known(useCalendar(weekOf(dayIn(timeZone, now()))))?.time_zone;
}

export function useChannels(): readonly Channel[] | undefined {
  const { outcome } = useRead('/api/v1/marketing/channels');
  return outcome?.type === 'ok' ? outcome.value.items : undefined;
}

/** Missing until it is known. */
export function useMedia(): readonly Media[] | undefined {
  const { outcome } = useRead('/api/v1/marketing/media');
  return outcome?.type === 'ok' ? outcome.value.items : undefined;
}

/** What a post needs before it can be planned, in words. */
export function useProblems(post: Post): readonly string[] {
  const texts = useMessages().marketingPage;
  return post.problems.map((problem) => fill(texts.problems[problem.type], { ...problem }));
}

/** Such as "Thursday, January 7, 10:00 AM", on the clock of the company. */
export function useMoment(zone: string): (moment: string) => string {
  const language = useLanguage();
  return (moment) => {
    const { day, time } = onClock(zone, moment);
    return `${dayText(day, language)}, ${timeText(time, language)}`;
  };
}

type State = Post['state'];

/** What can be done in which state. The server has the same list, and the last word. */
const DEEDS: readonly (readonly [Deed, Schemas['Permission'], readonly State[]])[] = [
  ['approve', 'marketing.approve', ['draft', 'waiting_approval']],
  ['ask', 'marketing.edit', ['draft']],
  ['back', 'marketing.approve', ['waiting_approval']],
  ['posted', 'marketing.edit', ['scheduled', 'reminded', 'failed']],
  ['change', 'marketing.edit', ['draft', 'waiting_approval', 'scheduled', 'failed']],
  ['move', 'marketing.edit', ['waiting_approval', 'scheduled']],
  ['cancel', 'marketing.edit', ['draft', 'waiting_approval', 'scheduled', 'reminded', 'failed']],
];
const NEEDS_READY: readonly Deed[] = ['approve', 'ask'];

export function deedsFor(
  me: Me | null | undefined,
  post: Post,
  channel: Channel | undefined,
): readonly Deed[] {
  // Nothing can be done for a channel that was removed.
  if (channel === undefined) {
    return [];
  }
  const isReady = post.problems.length === 0;
  return DEEDS.filter(
    ([deed, permission, states]) =>
      states.includes(post.state) &&
      (isReady || !NEEDS_READY.includes(deed)) &&
      canFor(me, permission, channel.studio_id),
  ).map(([deed]) => deed);
}
