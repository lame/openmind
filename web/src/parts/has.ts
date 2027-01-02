import type { Outcome } from '../api/client.ts';
import { useAside } from '../api/hooks.ts';
import type { Has } from './destinations.ts';
import { can, useMe } from './me.ts';

/** Undefined until there is an answer. Without a good one, it has none. */
const said = <T>(
  outcome: Outcome<T> | undefined,
  isSo: (value: T) => boolean,
): boolean | undefined => (outcome?.type === 'ok' ? isSo(outcome.value) : outcome && false);

/** What this studio uses, for what leads to its pages. */
export function useHas(): Has {
  // Only those who see the schedule are led to these, so nobody else asks.
  const isAtWork = can(useMe(), 'schedule.view');
  const instance = useAside(true, '/api/instance').outcome;
  const options = useAside(isAtWork, '/api/v1/appointments/options/office').outcome;
  const services = useAside(isAtWork, '/api/v1/services').outcome;
  return {
    private: said(options, ({ items }) => items.length > 0),
    courses: said(services, ({ items }) =>
      items.some(({ kind }) => kind === 'course' || kind === 'workshop'),
    ),
    videos: said(instance, ({ features }) => features.includes('videos')),
    webinars: said(instance, ({ features }) => features.includes('webinars')),
  };
}
