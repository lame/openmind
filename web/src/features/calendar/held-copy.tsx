import { type CSSProperties, type RefObject, useEffect, useMemo, useRef } from 'react';
import type { Clash } from '../../domain/clashes.ts';
import { onClock } from '../../domain/days.ts';
import { clockAt, type Spot } from '../../domain/moving.ts';
import { spanText } from '../../domain/short-times.ts';
import type { Span } from '../../domain/side-by-side.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import type { Column, Session, StaffLine } from './columns.ts';
import { columnIdAt } from './columns.ts';
import { type Held, useHeld, useHeldPart } from './held.ts';
import { type ClashLook, clashWords, sessionName, useClashLook } from './moving-text.ts';
import { clashOfMark, type PlanMark } from './plan-values.ts';
import { toneStyle } from './tone.ts';
import type { Moving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';
import style from './held-copy.module.css';

function useScrollOnKeys(ref: RefObject<HTMLDivElement | null>, moving: Moving, key: string): void {
  useEffect(() => {
    if (key === '') {
      return;
    }
    const held = moving.store.get();
    if (held === undefined) {
      return;
    }
    if (held.by !== 'keys' || held.stage !== 'held') {
      return;
    }
    const element = ref.current;
    if (element === null) {
      return;
    }
    if (typeof element.scrollIntoView === 'function') {
      element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  }, [moving, ref, key]);
}

const heldKey = (held: Held | undefined): string =>
  held === undefined
    ? ''
    : [
        held.to.day,
        String(held.to.start),
        String(held.to.minutes),
        held.to.who ?? '',
        held.to.room ?? '',
        held.by,
        held.stage,
      ].join('|');

function CopyWords({ held, look }: { readonly held: Held; readonly look: ClashLook }) {
  const time = spanText(clockAt(held.to.start), held.to.minutes, look.language);
  const { nameOf, nameOfOption } = look;
  const name = useMemo(
    () => sessionName(held.session, { nameOf, nameOfOption }),
    [held.session, nameOf, nameOfOption],
  );
  return (
    <span className={style['words']}>
      <strong>{time}</strong> <span>{name}</span>
    </span>
  );
}

function ClashLabel(input: {
  readonly clash: Clash;
  readonly spot: Spot;
  readonly look: ClashLook;
  readonly isEnd: boolean;
  readonly isBelow: boolean;
}) {
  const { clash, spot, look, isEnd, isBelow } = input;
  const labelClasses = [
    style['label'],
    isBelow ? style['below'] : style['above'],
    isEnd ? style['end'] : style['start'],
  ].filter((one) => one !== undefined);
  return <span className={labelClasses.join(' ')}>{clashWords(clash, spot, look)}</span>;
}

function copyTone(who: string | null, staff: readonly StaffLine[]): CSSProperties {
  const color =
    who === null
      ? undefined
      : teacherColor(
          who,
          staff.map((one) => one.person_id),
        );
  return toneStyle(color);
}

interface TimeCopyProps {
  readonly moving: Moving;
  readonly columns: readonly Column[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
}

function clampedPlace(input: {
  readonly spot: Spot;
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
}): { readonly top: number; readonly height: number } {
  const { spot, hours, hourPx, bodyHeight } = input;
  const rawTop = ((spot.start - hours.from) / 60) * hourPx;
  const rawBottom = rawTop + (spot.minutes / 60) * hourPx;
  const top = Math.max(0, Math.min(bodyHeight, rawTop));
  const bottom = Math.max(top, Math.min(bodyHeight, rawBottom));
  return { top, height: bottom - top };
}

/** What is held, where it would be in the hours of a day or a week. */
export function HeldCopy(props: TimeCopyProps) {
  const { moving, columns, hours, hourPx, bodyHeight, studio, staff, sessions } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const held = useHeld(moving.store);
  const ref = useRef<HTMLDivElement>(null);
  useScrollOnKeys(ref, moving, heldKey(held));
  if (held === undefined) {
    return null;
  }
  const columnId = columnIdAt(held.to, columns);
  const index = columns.findIndex((one) => one.id === columnId);
  if (index === -1) {
    return null;
  }
  const place = clampedPlace({ spot: held.to, hours, hourPx, bodyHeight });
  const box: CSSProperties = {
    ...copyTone(held.to.who, staff),
    gridColumn: `${index + 1} / ${index + 2}`,
    top: place.top,
    height: place.height,
  };
  return (
    <div ref={ref} className={style['copy']} style={box} aria-hidden="true">
      {held.clash !== undefined && (
        <ClashLabel
          clash={held.clash}
          spot={held.to}
          look={look}
          isEnd={index >= columns.length / 2}
          isBelow={place.top < 40}
        />
      )}
      <CopyWords held={held} look={look} />
    </div>
  );
}

function PlanWords({ mark, look }: { readonly mark: PlanMark; readonly look: ClashLook }) {
  const time = spanText(clockAt(mark.spot.start), mark.spot.minutes, look.language);
  return (
    <span className={style['words']}>
      <strong>{time}</strong>
      {mark.name !== '' && (
        <>
          {' '}
          <span>{mark.name}</span>
        </>
      )}
    </span>
  );
}

interface PlanCopyProps {
  readonly planning: Planning;
  readonly moving: Moving;
  readonly columns: readonly Column[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
}

/** The place that is being planned, as it stands in the hours of a day or a week. */
export function PlanCopy(props: PlanCopyProps) {
  const { planning, moving, columns, hours, hourPx, bodyHeight, studio, staff, sessions } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const { now } = usePlatform();
  const mark = useHeldPart(planning.mark, (one) => one);
  const pull = useHeldPart(planning.pull, (one) => one);
  const shown = pull ?? mark;
  if (shown === undefined) {
    return null;
  }
  const columnId = columnIdAt(shown.spot, columns);
  const index = columns.findIndex((one) => one.id === columnId);
  if (index === -1) {
    return null;
  }
  const place = clampedPlace({ spot: shown.spot, hours, hourPx, bodyHeight });
  const clash = clashOfMark(shown, sessions, onClock(studio.time_zone, now()));
  const box: CSSProperties = {
    ...copyTone(shown.spot.who, staff),
    gridColumn: `${index + 1} / ${index + 2}`,
    top: place.top,
    height: place.height,
  };
  return (
    <div
      className={`${style['copy']} ${style['planned']}`}
      style={box}
      aria-hidden="true"
      data-planned=""
    >
      {clash !== undefined && (
        <ClashLabel
          clash={clash}
          spot={shown.spot}
          look={look}
          isEnd={index >= columns.length / 2}
          isBelow={place.top < 40}
        />
      )}
      <PlanWords mark={shown} look={look} />
    </div>
  );
}

interface MonthCopyProps {
  readonly moving: Moving;
  readonly days: readonly string[];
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
}

/** What is held, in the cell of its day on the month. */
export function MonthHeldCopy(props: MonthCopyProps) {
  const { moving, days, studio, staff, sessions } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const held = useHeld(moving.store);
  const ref = useRef<HTMLDivElement>(null);
  useScrollOnKeys(ref, moving, heldKey(held));
  if (held === undefined) {
    return null;
  }
  const index = days.indexOf(held.to.day);
  if (index === -1) {
    return null;
  }
  const column = (index % 7) + 1;
  const row = Math.floor(index / 7) + 2;
  const place: CSSProperties = {
    gridColumn: `${column} / ${column + 1}`,
    gridRow: `${row} / ${row + 1}`,
  };
  return (
    <div ref={ref} className={style['monthCopy']} style={place} aria-hidden="true">
      <div className={style['monthBox']} style={copyTone(held.to.who, staff)}>
        {held.clash !== undefined && (
          <ClashLabel
            clash={held.clash}
            spot={held.to}
            look={look}
            isEnd={column === 7}
            isBelow={false}
          />
        )}
        <CopyWords held={held} look={look} />
      </div>
    </div>
  );
}
