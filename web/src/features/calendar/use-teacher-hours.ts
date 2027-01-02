import { useMemo } from 'react';
import { useReadIf } from '../../api/hooks.ts';
import type { Spot } from '../../domain/moving.ts';
import { isOpenThen, type OpenLine } from '../../domain/open-hours.ts';
import type { Messages } from '../../i18n/messages.ts';
import { openLine } from '../../parts/open-lines.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import type { StaffLine } from './columns.ts';
import { teacherName } from './moving-text.ts';

/** The free hours of a teacher, read once for all who show them. */
export function useTeacherHours(
  studio: Studio,
  who: string | null,
): readonly OpenLine[] | undefined {
  const reading = useReadIf(who !== null, '/api/v1/appointments/hours', {
    studio_id: studio.studio_id,
    person_id: who ?? '',
  });
  const outcome = reading.outcome;
  return useMemo(() => {
    if (who === null || outcome?.type !== 'ok') {
      return undefined;
    }
    return outcome.value.hours.map(openLine);
  }, [who, outcome]);
}

/** What to say when the teacher of a private session is not free at that place. */
export function outsideHoursWords(input: {
  readonly lines: readonly OpenLine[] | undefined;
  readonly spot: Spot;
  readonly staff: readonly StaffLine[];
  readonly texts: Messages['calendarPage']['moving'];
}): string | undefined {
  const { lines, spot, staff, texts } = input;
  if (lines === undefined || isOpenThen(lines, spot)) {
    return undefined;
  }
  const teacher = teacherName(spot.who, staff);
  return teacher === undefined ? undefined : texts.outsideHours(teacher);
}
