import { type RefObject, useEffect, useRef } from 'react';
import {
  columnAt,
  draggedTo,
  halfHourAt,
  minuteAt,
  pulledSpan,
  stretchedTo,
} from '../../domain/moving.ts';
import type { Span } from '../../domain/side-by-side.ts';
import type { Column, Session } from './columns.ts';
import { spotOf } from './held.ts';
import { type PlanTarget, targetOfColumn } from './plan-values.ts';
import type { Moving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';

interface PointerFacts {
  readonly sessions: readonly Session[];
  readonly columns: readonly Column[];
  readonly days: readonly string[];
  readonly hourPx: number;
  readonly span: Span;
}

interface PointerInput {
  readonly box: RefObject<HTMLDivElement | null>;
  readonly moving: Moving;
  readonly isMonth: boolean;
  readonly facts: PointerFacts;
  readonly planning?: Planning | undefined;
}

interface Press {
  readonly id: number;
  readonly type: string;
  readonly session: Session;
  readonly startX: number;
  readonly startY: number;
  readonly pull: boolean;
  readonly grabbed: number;
  readonly signal: AbortController;
  lifted: boolean;
  lastX: number;
  lastY: number;
  timer: ReturnType<typeof setTimeout> | undefined;
  scroll: ReturnType<typeof setInterval> | undefined;
}

interface PlanPress {
  readonly id: number;
  readonly type: string;
  readonly day: string;
  readonly target: PlanTarget;
  readonly startMinute: number;
  readonly startX: number;
  readonly startY: number;
  readonly signal: AbortController;
  armed: boolean;
  pulled: boolean;
  lastX: number;
  lastY: number;
  timer: ReturnType<typeof setTimeout> | undefined;
  scroll: ReturnType<typeof setInterval> | undefined;
  spanKey: string;
}

interface Swallow {
  readonly abort: AbortController;
  readonly timer: ReturnType<typeof setTimeout>;
}

interface Control {
  readonly box: HTMLDivElement;
  readonly moving: Moving;
  readonly planning: RefObject<Planning | undefined>;
  readonly isMonth: boolean;
  readonly latest: RefObject<PointerFacts>;
  press: Press | undefined;
  planPress: PlanPress | undefined;
  swallow: Swallow | undefined;
}

const EDGE = 36;
const TOP_EDGE = 70;
const STEP_PX = 12;
const STEP_MS = 30;

type PressEvent = Pick<PointerEvent, 'button' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>;

const hasModifier = (event: PressEvent): boolean =>
  event.ctrlKey || event.metaKey || event.altKey || event.shiftKey;

const matches = (press: Press, event: PointerEvent): boolean => event.pointerId === press.id;

function stopElement(target: EventTarget | null): Element | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  return target.closest('[data-stop]') ?? undefined;
}

function withinLowerEdge(stop: Element, clientY: number): boolean {
  const rect = stop.getBoundingClientRect();
  return rect.height > 0 && clientY >= rect.bottom - 7 && clientY <= rect.bottom;
}

function minuteAtPoint(control: Control, clientY: number): number | undefined {
  const hours = control.box.querySelector('[data-hours]');
  if (hours === null) {
    return undefined;
  }
  const facts = control.latest.current;
  if (facts.hourPx <= 0) {
    return undefined;
  }
  const rect = hours.getBoundingClientRect();
  return minuteAt(clientY, { top: rect.top, hourPx: facts.hourPx, from: facts.span.from });
}

function columnIndexAt(box: HTMLElement, clientX: number): number {
  const rects = [...box.querySelectorAll('[data-column]')].map((one) => {
    const rect = one.getBoundingClientRect();
    return { left: rect.left, right: rect.right };
  });
  return columnAt(clientX, rects);
}

function dayAt(
  box: HTMLElement,
  days: readonly string[],
  x: number,
  y: number,
): string | undefined {
  const rects = [...box.querySelectorAll('[data-day]')].map((one) => one.getBoundingClientRect());
  if (rects.length === 0) {
    return undefined;
  }
  const columns = rects.slice(0, 7).map((rect) => ({ left: rect.left, right: rect.right }));
  const rows: { readonly left: number; readonly right: number }[] = [];
  for (let row = 0; row * 7 < days.length; row += 1) {
    const rect = rects[row * 7];
    if (rect !== undefined) {
      rows.push({ left: rect.top, right: rect.bottom });
    }
  }
  const column = columnAt(x, columns);
  const row = columnAt(y, rows);
  const index = row * 7 + column;
  if (column < 0 || row < 0 || index >= days.length) {
    return undefined;
  }
  return days[index];
}

const sideWay = (x: number, left: number, right: number): number => {
  if (x < left + EDGE) {
    return -1;
  }
  return x > right - EDGE ? 1 : 0;
};

const upWay = (y: number, top: number, bottom: number): number => {
  if (y < top + TOP_EDGE) {
    return -1;
  }
  return y > bottom - EDGE ? 1 : 0;
};

function edgeOf(control: Control, x: number, y: number): { dx: number; dy: number } | undefined {
  const rect = control.box.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) {
    return undefined;
  }
  const dx = sideWay(x, rect.left, rect.right);
  const dy = upWay(y, rect.top, rect.bottom);
  return dx === 0 && dy === 0 ? undefined : { dx, dy };
}

function stopScroll(press: Press): void {
  if (press.scroll !== undefined) {
    clearInterval(press.scroll);
    press.scroll = undefined;
  }
}

function updateScroll(control: Control, press: Press): void {
  if (edgeOf(control, press.lastX, press.lastY) === undefined) {
    stopScroll(press);
    return;
  }
  if (press.scroll !== undefined) {
    return;
  }
  press.scroll = setInterval(() => {
    if (control.press !== press || !press.lifted) {
      stopScroll(press);
      return;
    }
    const way = edgeOf(control, press.lastX, press.lastY);
    if (way === undefined) {
      stopScroll(press);
      return;
    }
    control.box.scrollLeft += way.dx * STEP_PX;
    control.box.scrollTop += way.dy * STEP_PX;
    applyPointer(control, press);
  }, STEP_MS);
}

function applyPointer(control: Control, press: Press): void {
  const held = control.moving.store.get();
  if (held?.by !== 'pointer') {
    return;
  }
  const facts = control.latest.current;
  if (control.isMonth) {
    const day = dayAt(control.box, facts.days, press.lastX, press.lastY);
    if (day !== undefined) {
      control.moving.moveTo({ ...held.from, day });
    }
    return;
  }
  const index = columnIndexAt(control.box, press.lastX);
  const target = control.moving.targetsFor(held.session, facts.columns)[index];
  const minute = minuteAtPoint(control, press.lastY);
  if (target === undefined || minute === undefined) {
    return;
  }
  const spot = press.pull
    ? stretchedTo(held.from, minute)
    : draggedTo(held.from, { minute, grabbed: press.grabbed, target }, facts.span);
  control.moving.moveTo(spot);
}

function vibrate(): void {
  if (typeof navigator.vibrate === 'function') {
    navigator.vibrate(12);
  }
}

function keyWith(control: Control, press: Press, event: KeyboardEvent): void {
  if (event.key !== 'Escape' || control.press !== press) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  const wasLifted = press.lifted;
  if (wasLifted) {
    control.moving.leave();
  }
  endPress(control);
  if (wasLifted) {
    swallowClick(control);
  }
}

function liftPress(control: Control, press: Press): boolean {
  if (press.lifted) {
    return true;
  }
  if (press.timer !== undefined) {
    clearTimeout(press.timer);
    press.timer = undefined;
  }
  if (!control.moving.lift(press.session, 'pointer')) {
    endPress(control);
    return false;
  }
  press.lifted = true;
  window.addEventListener(
    'keydown',
    (event) => {
      keyWith(control, press, event);
    },
    { capture: true, signal: press.signal.signal },
  );
  if (press.type === 'touch') {
    vibrate();
  }
  return true;
}

function liftByTimer(control: Control, press: Press): void {
  if (control.press !== press) {
    return;
  }
  press.timer = undefined;
  liftPress(control, press);
}

function moveWith(control: Control, press: Press, event: PointerEvent): void {
  if (!matches(press, event) || control.press !== press) {
    return;
  }
  press.lastX = event.clientX;
  press.lastY = event.clientY;
  if (press.lifted) {
    applyPointer(control, press);
    updateScroll(control, press);
    return;
  }
  const distance = Math.hypot(event.clientX - press.startX, event.clientY - press.startY);
  if (press.type === 'touch') {
    if (distance > 8) {
      endPress(control);
    }
    return;
  }
  if (distance >= 4 && liftPress(control, press)) {
    event.preventDefault();
    applyPointer(control, press);
    updateScroll(control, press);
  }
}

function endPress(control: Control): void {
  const press = control.press;
  if (press === undefined) {
    return;
  }
  control.press = undefined;
  if (press.timer !== undefined) {
    clearTimeout(press.timer);
  }
  stopScroll(press);
  press.signal.abort();
}

function clearSwallow(control: Control): void {
  const one = control.swallow;
  if (one === undefined) {
    return;
  }
  control.swallow = undefined;
  clearTimeout(one.timer);
  one.abort.abort();
}

function swallowClick(control: Control): void {
  clearSwallow(control);
  const abort = new AbortController();
  const timer = setTimeout(() => {
    clearSwallow(control);
  }, 100);
  control.swallow = { abort, timer };
  window.addEventListener(
    'click',
    (event) => {
      event.preventDefault();
      event.stopPropagation();
      clearSwallow(control);
    },
    { capture: true, signal: abort.signal },
  );
}

function upWith(control: Control, press: Press, event: PointerEvent): void {
  if (!matches(press, event) || control.press !== press) {
    return;
  }
  const wasLifted = press.lifted;
  if (wasLifted) {
    control.moving.putDown();
  }
  endPress(control);
  if (wasLifted) {
    swallowClick(control);
  }
}

function cancelWith(control: Control, press: Press, event: PointerEvent): void {
  if (!matches(press, event) || control.press !== press) {
    return;
  }
  const wasLifted = press.lifted;
  if (wasLifted) {
    control.moving.leave();
  }
  endPress(control);
  if (wasLifted) {
    swallowClick(control);
  }
}

function onTouchMove(control: Control, event: Event): void {
  const held = control.moving.store.get();
  const press = control.press;
  if (held?.by === 'pointer' && press?.lifted === true) {
    event.preventDefault();
    return;
  }
  // Once a finger has rested, the browser must not begin to scroll with its first step.
  if (control.planPress?.armed === true) {
    event.preventDefault();
  }
}

function onContextMenu(control: Control, event: Event): void {
  if (control.press?.type === 'touch' || control.planPress?.type === 'touch') {
    event.preventDefault();
  }
}

function listen(control: Control, press: Press): void {
  const signal = press.signal.signal;
  window.addEventListener(
    'pointermove',
    (event) => {
      moveWith(control, press, event);
    },
    { signal },
  );
  window.addEventListener(
    'pointerup',
    (event) => {
      upWith(control, press, event);
    },
    { signal },
  );
  window.addEventListener(
    'pointercancel',
    (event) => {
      cancelWith(control, press, event);
    },
    { signal },
  );
}

interface Liftable {
  readonly stop: Element;
  readonly session: Session;
  readonly reach: 'all' | 'place';
}

function liftableAt(control: Control, event: PointerEvent): Liftable | undefined {
  const stop = stopElement(event.target);
  if (stop === undefined) {
    return undefined;
  }
  const id = stop.getAttribute('data-stop');
  if (id === null) {
    return undefined;
  }
  const session = control.latest.current.sessions.find((one) => one.session_id === id);
  if (session === undefined) {
    return undefined;
  }
  const reach = control.moving.reachOf(session);
  return reach === 'none' ? undefined : { stop, session, reach };
}

const isMainPress = (event: PressEvent): boolean => event.button === 0 && !hasModifier(event);

const canBegin = (control: Control, event: PointerEvent): boolean =>
  control.press === undefined &&
  control.planPress === undefined &&
  control.moving.store.get() === undefined &&
  isMainPress(event);

function pullsLength(
  control: Control,
  event: PointerEvent,
  stop: Element,
  reach: 'all' | 'place',
): boolean {
  return (
    event.pointerType !== 'touch' &&
    reach === 'all' &&
    !control.isMonth &&
    withinLowerEdge(stop, event.clientY)
  );
}

function begin(control: Control, event: PointerEvent): void {
  if (!canBegin(control, event)) {
    return;
  }
  const liftable = liftableAt(control, event);
  if (liftable === undefined) {
    beginPlan(control, event);
    return;
  }
  const { stop, session, reach } = liftable;
  const pull = pullsLength(control, event, stop, reach);
  const minute = control.isMonth ? undefined : minuteAtPoint(control, event.clientY);
  const grabbed = minute === undefined ? 0 : minute - spotOf(session).start;
  const press: Press = {
    id: event.pointerId,
    type: event.pointerType,
    session,
    startX: event.clientX,
    startY: event.clientY,
    pull,
    grabbed,
    signal: new AbortController(),
    lifted: false,
    lastX: event.clientX,
    lastY: event.clientY,
    timer: undefined,
    scroll: undefined,
  };
  control.press = press;
  listen(control, press);
  if (event.pointerType === 'touch') {
    press.timer = setTimeout(() => {
      liftByTimer(control, press);
    }, 350);
  }
}

function planStartAt(
  control: Control,
  target: EventTarget | null,
): { readonly day: string; readonly target: PlanTarget } | undefined {
  if (!(target instanceof Element) || target.closest('button') !== null) {
    return undefined;
  }
  const column = target.closest('[data-column]');
  if (column === null) {
    return undefined;
  }
  const id = column.getAttribute('data-column');
  const found = control.latest.current.columns.find((one) => one.id === id);
  return found === undefined ? undefined : { day: found.day, target: targetOfColumn(found) };
}

function stopPlanScroll(press: PlanPress): void {
  if (press.scroll !== undefined) {
    clearInterval(press.scroll);
    press.scroll = undefined;
  }
}

function planPreview(control: Control, press: PlanPress, minute: number): void {
  const span = pulledSpan(press.startMinute, minute);
  const key = `${String(span.start)}:${String(span.minutes)}`;
  if (key === press.spanKey) {
    return;
  }
  press.spanKey = key;
  control.planning.current?.preview({
    spot: {
      day: press.day,
      start: span.start,
      minutes: span.minutes,
      who: press.target.who ?? null,
      room: press.target.room ?? null,
    },
    name: '',
    isPrivate: false,
  });
}

function applyPlan(control: Control, press: PlanPress): void {
  const minute = minuteAtPoint(control, press.lastY);
  if (minute !== undefined) {
    planPreview(control, press, minute);
  }
}

function updatePlanScroll(control: Control, press: PlanPress): void {
  if (edgeOf(control, press.lastX, press.lastY) === undefined) {
    stopPlanScroll(press);
    return;
  }
  if (press.scroll !== undefined) {
    return;
  }
  press.scroll = setInterval(() => {
    if (control.planPress !== press || !press.pulled) {
      stopPlanScroll(press);
      return;
    }
    const way = edgeOf(control, press.lastX, press.lastY);
    if (way === undefined) {
      stopPlanScroll(press);
      return;
    }
    control.box.scrollLeft += way.dx * STEP_PX;
    control.box.scrollTop += way.dy * STEP_PX;
    applyPlan(control, press);
  }, STEP_MS);
}

function endPlanPress(control: Control): void {
  const press = control.planPress;
  if (press === undefined) {
    return;
  }
  control.planPress = undefined;
  if (press.timer !== undefined) {
    clearTimeout(press.timer);
  }
  stopPlanScroll(press);
  press.signal.abort();
}

function keyPlan(control: Control, press: PlanPress, event: KeyboardEvent): void {
  if (event.key !== 'Escape' || control.planPress !== press) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  const wasPulled = press.pulled;
  control.planning.current?.preview(undefined);
  endPlanPress(control);
  if (wasPulled) {
    swallowClick(control);
  }
}

function matchesPlan(press: PlanPress, event: PointerEvent): boolean {
  return event.pointerId === press.id;
}

function startPlanPull(control: Control, press: PlanPress, event: PointerEvent): void {
  press.pulled = true;
  if (press.type === 'touch') {
    vibrate();
  }
  event.preventDefault();
  applyPlan(control, press);
  updatePlanScroll(control, press);
}

function movePlan(control: Control, press: PlanPress, event: PointerEvent): void {
  if (!matchesPlan(press, event) || control.planPress !== press) {
    return;
  }
  press.lastX = event.clientX;
  press.lastY = event.clientY;
  if (press.pulled) {
    applyPlan(control, press);
    updatePlanScroll(control, press);
    return;
  }
  if (press.type === 'touch' && !press.armed) {
    if (Math.hypot(event.clientX - press.startX, event.clientY - press.startY) > 8) {
      endPlanPress(control);
    }
    return;
  }
  if (Math.abs(event.clientY - press.startY) <= 4) {
    return;
  }
  startPlanPull(control, press, event);
}

function upPlan(control: Control, press: PlanPress, event: PointerEvent): void {
  if (!matchesPlan(press, event) || control.planPress !== press) {
    return;
  }
  const wasPulled = press.pulled;
  endPlanPress(control);
  control.planning.current?.preview(undefined);
  if (!wasPulled) {
    return;
  }
  const minute = minuteAtPoint(control, press.lastY);
  const span = pulledSpan(press.startMinute, minute ?? press.startMinute);
  control.planning.current?.openFromPlace({
    day: press.day,
    start: span.start,
    minutes: span.minutes,
    target: press.target,
  });
  swallowClick(control);
}

function cancelPlan(control: Control, press: PlanPress, event: PointerEvent): void {
  if (!matchesPlan(press, event) || control.planPress !== press) {
    return;
  }
  const wasPulled = press.pulled;
  control.planning.current?.preview(undefined);
  endPlanPress(control);
  if (wasPulled) {
    swallowClick(control);
  }
}

function armPlan(control: Control, press: PlanPress): void {
  if (control.planPress !== press) {
    return;
  }
  press.timer = undefined;
  press.armed = true;
}

function listenPlan(control: Control, press: PlanPress): void {
  const signal = press.signal.signal;
  window.addEventListener(
    'pointermove',
    (event) => {
      movePlan(control, press, event);
    },
    { capture: true, signal },
  );
  window.addEventListener(
    'pointerup',
    (event) => {
      upPlan(control, press, event);
    },
    { capture: true, signal },
  );
  window.addEventListener(
    'pointercancel',
    (event) => {
      cancelPlan(control, press, event);
    },
    { capture: true, signal },
  );
  window.addEventListener(
    'keydown',
    (event) => {
      keyPlan(control, press, event);
    },
    { capture: true, signal },
  );
}

function beginPlan(control: Control, event: PointerEvent): void {
  const planning = control.planning.current;
  if (!planning?.canPlan) {
    return;
  }
  const at = planStartAt(control, event.target);
  if (at === undefined) {
    return;
  }
  const minute = minuteAtPoint(control, event.clientY);
  if (minute === undefined) {
    return;
  }
  const press: PlanPress = {
    id: event.pointerId,
    type: event.pointerType,
    day: at.day,
    target: at.target,
    startMinute: minute,
    startX: event.clientX,
    startY: event.clientY,
    signal: new AbortController(),
    armed: false,
    pulled: false,
    lastX: event.clientX,
    lastY: event.clientY,
    timer: undefined,
    scroll: undefined,
    spanKey: '',
  };
  control.planPress = press;
  listenPlan(control, press);
  if (event.pointerType === 'touch') {
    press.timer = setTimeout(() => {
      armPlan(control, press);
    }, 350);
  }
}

function onBoxClick(control: Control, event: MouseEvent): void {
  const planning = control.planning.current;
  if (!planning?.canPlan) {
    return;
  }
  if (event.defaultPrevented || control.moving.store.get() !== undefined) {
    return;
  }
  if (!isMainPress(event)) {
    return;
  }
  const at = planStartAt(control, event.target);
  if (at === undefined) {
    return;
  }
  const minute = minuteAtPoint(control, event.clientY);
  if (minute === undefined) {
    return;
  }
  planning.openFromPlace({
    day: at.day,
    start: halfHourAt(minute),
    minutes: undefined,
    target: at.target,
  });
}

function attach(control: Control): () => void {
  const { box } = control;
  const down = (event: PointerEvent) => {
    begin(control, event);
  };
  const touch = (event: Event) => {
    onTouchMove(control, event);
  };
  const menu = (event: Event) => {
    onContextMenu(control, event);
  };
  const click = (event: MouseEvent) => {
    onBoxClick(control, event);
  };
  box.addEventListener('pointerdown', down);
  box.addEventListener('touchmove', touch, { passive: false });
  box.addEventListener('contextmenu', menu);
  box.addEventListener('click', click);
  return () => {
    box.removeEventListener('pointerdown', down);
    box.removeEventListener('touchmove', touch);
    box.removeEventListener('contextmenu', menu);
    box.removeEventListener('click', click);
    endPress(control);
    endPlanPress(control);
    clearSwallow(control);
  };
}

/** Lifts a session by mouse, pen or finger, and follows it while it is held. */
export function usePointer(input: PointerInput): void {
  const { box, moving, planning, isMonth, facts } = input;
  const latest = useRef<PointerFacts>(facts);
  const planned = useRef<Planning | undefined>(planning);
  useEffect(() => {
    latest.current = facts;
    planned.current = planning;
  });
  useEffect(() => {
    const element = box.current;
    if (element === null) {
      return undefined;
    }
    const control: Control = {
      box: element,
      moving,
      planning: planned,
      isMonth,
      latest,
      press: undefined,
      planPress: undefined,
      swallow: undefined,
    };
    return attach(control);
  }, [box, moving, isMonth, latest, planned]);
}
