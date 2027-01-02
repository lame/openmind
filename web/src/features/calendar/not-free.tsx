import { notFreeOn } from '../../domain/free-hours.ts';
import type { Span } from '../../domain/side-by-side.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import type { Column } from './columns.ts';
import { type Held, useHeldPart } from './held.ts';
import type { PlanMark } from './plan-values.ts';
import type { Moving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';
import { useTeacherHours } from './use-teacher-hours.ts';
import style from './not-free.module.css';

interface NotFreeProps {
  readonly column: Column;
  readonly hours: Span;
  readonly hourPx: number;
  readonly studio: Studio;
  readonly moving: Moving;
  readonly planning: Planning;
}

const heldWho = (held: Held | undefined): string | null => {
  if (held?.session.appointment_option_id == null) {
    return null;
  }
  return held.to.who;
};

const markWho = (mark: PlanMark | undefined): string | null => {
  if (mark?.isPrivate !== true) {
    return null;
  }
  return mark.spot.who;
};

const pullWho = (pull: PlanMark | undefined): string | null | undefined => {
  if (pull === undefined) {
    return undefined;
  }
  return pull.isPrivate ? pull.spot.who : null;
};

function hatches(column: Column, who: string): boolean {
  switch (column.kind) {
    case 'day':
    case 'room':
    case 'noRoom':
    case 'otherRoom':
      return true;
    case 'teacher':
      return column.who === who;
    case 'noTeacher':
    case 'otherTeacher':
      return false;
  }
}

/** The time in which the teacher of a private session is not free, hatched in its columns. */
export function NotFree(props: NotFreeProps) {
  const { column, hours, hourPx, studio, moving, planning } = props;
  const held = useHeldPart(moving.store, heldWho);
  const mark = useHeldPart(planning.mark, markWho);
  const pull = useHeldPart(planning.pull, pullWho);
  const planned = pull === undefined ? mark : pull;
  const who = held ?? planned;
  const lines = useTeacherHours(studio, who);
  if (who === null || lines === undefined || !hatches(column, who)) {
    return null;
  }
  const bands = notFreeOn(lines, column.day, hours);
  if (bands.length === 0) {
    return null;
  }
  return (
    <div className={style['notFree']} aria-hidden="true">
      {bands.map((band) => (
        <div
          key={`${String(band.from)}:${String(band.to)}`}
          className={style['band']}
          data-not-free=""
          style={{
            top: ((band.from - hours.from) / 60) * hourPx,
            height: ((band.to - band.from) / 60) * hourPx,
          }}
        />
      ))}
    </div>
  );
}
