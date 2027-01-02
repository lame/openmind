import {
  type CSSProperties,
  type ReactNode,
  type Ref,
  type RefObject,
  useEffect,
  useMemo,
  useRef,
} from 'react';
import { onClock } from '../../domain/days.ts';
import { clockAt, type Spot } from '../../domain/moving.ts';
import { spanText } from '../../domain/short-times.ts';
import type { Span } from '../../domain/side-by-side.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import type { Column, Session, StaffLine } from './columns.ts';
import { columnIdAt } from './columns.ts';
import { type Held, type Lifted, useHeld, useHeldPart } from './held.ts';
import type { Mover } from './mover.ts';
import { type ClashLook, clashWords, sessionName, useClashLook } from './moving-text.ts';
import { clashOfMark, type PlanMark } from './plan-values.ts';
import { toneStyle } from './tone.ts';
import type { Moving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';
import style from './held-copy.module.css';

export function useScrollOnKeys(
  ref: RefObject<HTMLDivElement | null>,
  moving: Mover,
  key: string,
): void {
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

export const heldKey = (held: Lifted | undefined): string =>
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

function ClashLabel(input: {
  readonly words: string;
  readonly isEnd: boolean;
  readonly isBelow: boolean;
}) {
  const { words, isEnd, isBelow } = input;
  const labelClasses = [
    style['label'],
    isBelow ? style['below'] : style['above'],
    isEnd ? style['end'] : style['start'],
  ].filter((one) => one !== undefined);
  return <span className={labelClasses.join(' ')}>{words}</span>;
}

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

interface CopyPlace {
  readonly column: number;
  readonly columns: number;
  readonly top: number;
  readonly height: number;
}

interface CopyBoxProps {
  readonly place: CopyPlace;
  readonly tone: CSSProperties;
  readonly words: ReactNode;
  readonly label?: string | undefined;
  readonly isPlanned?: boolean | undefined;
  readonly ref?: Ref<HTMLDivElement> | undefined;
}

/** One box over the grid, with what is held or planned in it. */
export function CopyBox({ place, tone, words, label, isPlanned = false, ref }: CopyBoxProps) {
  const box: CSSProperties = {
    ...tone,
    gridColumn: `${place.column + 1} / ${place.column + 2}`,
    top: place.top,
    height: place.height,
  };
  const classes = isPlanned ? `${style['copy']} ${style['planned']}` : style['copy'];
  return (
    <div
      ref={ref}
      className={classes}
      style={box}
      aria-hidden="true"
      data-planned={isPlanned ? '' : undefined}
    >
      {label !== undefined && (
        <ClashLabel
          words={label}
          isEnd={place.column >= place.columns / 2}
          isBelow={place.top < 40}
        />
      )}
      {words}
    </div>
  );
}

export function clampedPlace(input: {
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
  const label = held.clash === undefined ? undefined : clashWords(held.clash, held.to, look);
  return (
    <CopyBox
      ref={ref}
      place={{ column: index, columns: columns.length, ...place }}
      tone={copyTone(held.to.who, staff)}
      words={<CopyWords held={held} look={look} />}
      label={label}
    />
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
  const label = clash === undefined ? undefined : clashWords(clash, shown.spot, look);
  return (
    <CopyBox
      place={{ column: index, columns: columns.length, ...place }}
      tone={copyTone(shown.spot.who, staff)}
      words={<PlanWords mark={shown} look={look} />}
      label={label}
      isPlanned
    />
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
            words={clashWords(held.clash, held.to, look)}
            isEnd={column === 7}
            isBelow={false}
          />
        )}
        <CopyWords held={held} look={look} />
      </div>
    </div>
  );
}
