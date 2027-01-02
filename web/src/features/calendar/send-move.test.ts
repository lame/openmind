import { expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { minutesOf } from '../../domain/day-grid.ts';
import { momentOn } from '../../domain/days.ts';
import type { Spot } from '../../domain/moving.ts';
import { bay, plan, tuesday } from '../../testing/harbour-week.ts';
import type { Session } from './columns.ts';
import { type Held, spotOf } from './held.ts';
import { needsQuestion, sendMove, sendUndo, seriesInput, seriesWay } from './send-move.ts';

const spot = (changes: Partial<Spot> = {}): Spot => ({
  day: '2027-01-06',
  start: minutesOf('10:15'),
  minutes: 75,
  who: 'per_3',
  room: 'rom_2',
  ...changes,
});

it('changes a class with the version that it had when it was lifted', () => {
  expect(sendMove({ studio: bay.studio, session: tuesday, to: spot() })).toEqual({
    path: '/api/v1/sessions/change',
    input: {
      studio_id: 'stu_1',
      session_id: 'ses_1',
      day: '2027-01-06',
      plan: {
        ...plan,
        time: '10:15',
        minutes: 75,
        instructor_id: 'per_3',
        room_id: 'rom_2',
      },
      version: 1,
    },
  });
});

it('keeps a class without a teacher or room as a class without them', () => {
  const sent = sendMove({
    studio: bay.studio,
    session: tuesday,
    to: spot({ who: null, room: null }),
  });
  expect(sent?.path).toBe('/api/v1/sessions/change');
  expect(sent?.input).toMatchObject({
    plan: { time: '10:15', minutes: 75, instructor_id: null, room_id: null },
  });
});

it('moves a private session of a client by its booking to the moment of the studio', () => {
  const priv: Session = {
    ...tuesday,
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  };
  expect(sendMove({ studio: bay.studio, session: priv, to: spot({ who: 'per_2' }) })).toEqual({
    path: '/api/v1/appointments/move-for-client',
    input: {
      studio_id: 'stu_1',
      booking_id: 'bok_1',
      starts_at: momentOn('America/New_York', { day: '2027-01-06', time: '10:15' }),
      instructor_id: 'per_2',
      version: 1,
    },
  });
});

it('sends nothing for a private session without its client', () => {
  const priv: Session = { ...tuesday, appointment_option_id: 'apo_1' };
  expect(sendMove({ studio: bay.studio, session: priv, to: spot() })).toBeUndefined();
});

type Series = Schemas['SeriesInfo'];

const series = (changes: Partial<Series> = {}): Series => ({
  series_id: 'ser_1',
  service_id: 'svc_1',
  from: '2027-01-05',
  repeats: { days: ['tuesday'], every_weeks: 1, until: null },
  plan,
  version: 4,
  ...changes,
});

const heldAt = (to: Partial<Spot> = {}, changes: Partial<Session> = {}): Held => {
  const session = { ...tuesday, ...changes };
  const from = spotOf(session);
  return {
    id: session.session_id,
    session,
    from,
    to: { ...from, ...to },
    by: 'keys',
    clash: undefined,
    stage: 'held',
  };
};

const moved = (day: string, changes: Partial<Spot> = {}): Held =>
  heldAt({ ...spotOf(tuesday), day, ...changes });

it('asks before moving a class with someone in it or in a series, and always for a private one', () => {
  expect(needsQuestion(heldAt({}, { series_id: null }))).toBe(false);
  expect(needsQuestion(heldAt({}, { series_id: null, booked: 1 }))).toBe(true);
  expect(needsQuestion(heldAt({}, { series_id: null, waiting: 1 }))).toBe(true);
  expect(needsQuestion(heldAt({}, { booked: 0, waiting: 0 }))).toBe(true);
  expect(needsQuestion(heldAt({}, { series_id: null, appointment_option_id: 'apo_1' }))).toBe(true);
});

it('tells whether a whole series can move, and why not', () => {
  expect(seriesWay(heldAt({}, { series_id: null }), '2027-01-01', series())).toBe('none');
  expect(seriesWay(heldAt(), '2027-01-01', undefined)).toBe('none');
  expect(seriesWay(heldAt({}, { changed: true }), '2027-01-05', series())).toBe('changed');
  expect(seriesWay(heldAt(), '2027-01-05', series())).toBe('today');
  expect(seriesWay(heldAt(), '2027-01-06', series())).toBe('today');
  expect(seriesWay(heldAt({ day: '2027-01-06' }), '2027-01-06', series())).toBe('today');
  expect(seriesWay(heldAt(), '2027-01-04', series())).toBe('open');
  expect(seriesWay(heldAt({ day: '2027-01-11' }), '2027-01-04', series())).toBe('open');
  expect(seriesWay(heldAt({ day: '2027-01-12' }), '2027-01-04', series())).toBe('far');
  expect(seriesWay(heldAt({ day: '2026-12-30' }), '2026-12-20', series())).toBe('open');
  expect(seriesWay(heldAt({ day: '2026-12-29' }), '2026-12-20', series())).toBe('far');
});

it('moves a series over the end of the week', () => {
  const held = moved('2027-01-06');
  const weekly = series({
    repeats: { days: ['sunday', 'thursday'], every_weeks: 1, until: null },
  });
  expect(seriesInput('stu_1', held, weekly)).toMatchObject({
    repeats: { days: ['monday', 'friday'] },
    shift_days: 1,
  });
});

it('moves the last day of a series along with its days', () => {
  const held = moved('2027-01-07');
  const weekly = series({
    repeats: { days: ['tuesday'], every_weeks: 1, until: '2027-03-30' },
  });
  expect(seriesInput('stu_1', held, weekly)).toEqual({
    studio_id: 'stu_1',
    series_id: 'ser_1',
    from: '2027-01-05',
    repeats: { days: ['thursday'], every_weeks: 1, until: '2027-04-01' },
    plan,
    shift_days: 2,
    version: 4,
  });
});

it('replaces only the parts of the plan of a series that changed', () => {
  const custom = series({ plan: { ...plan, capacity: 12, time: '08:00' } });
  const timeAndMinutes = moved('2027-01-06', {
    start: minutesOf('10:15'),
    minutes: 75,
  });
  expect(seriesInput('stu_1', timeAndMinutes, custom).plan).toEqual({
    ...custom.plan,
    time: '10:15',
    minutes: 75,
  });
  const others = moved('2027-01-06', { who: 'per_3', room: 'rom_2' });
  expect(seriesInput('stu_1', others, custom).plan).toEqual({
    ...custom.plan,
    instructor_id: 'per_3',
    room_id: 'rom_2',
  });
});

it('puts a class back with the old day and plan and the next version', () => {
  const session: Session = { ...tuesday, version: 5 };
  const held = heldAt({}, { version: 5 });
  expect(sendUndo({ studio: bay.studio, held, series: undefined, newSeriesId: undefined })).toEqual(
    {
      path: '/api/v1/sessions/change',
      input: {
        studio_id: 'stu_1',
        session_id: 'ses_1',
        day: '2027-01-05',
        plan: session.plan,
        version: 6,
      },
    },
  );
});

it('puts a private session back at its moment and with its teacher', () => {
  const priv: Session = {
    ...tuesday,
    series_id: null,
    appointment_option_id: 'apo_1',
    plan: { ...plan, instructor_id: 'per_3' },
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  };
  const held = heldAt({}, priv);
  expect(sendUndo({ studio: bay.studio, held, series: undefined, newSeriesId: undefined })).toEqual(
    {
      path: '/api/v1/appointments/move-for-client',
      input: {
        studio_id: 'stu_1',
        booking_id: 'bok_1',
        starts_at: tuesday.when.starts_at,
        instructor_id: 'per_3',
        version: 2,
      },
    },
  );
});

it('puts a whole series back through the new series with the opposite shift', () => {
  const held = moved('2027-01-07');
  const old = series({
    repeats: { days: ['tuesday'], every_weeks: 1, until: '2027-03-30' },
  });
  expect(sendUndo({ studio: bay.studio, held, series: old, newSeriesId: 'ser_2' })).toEqual({
    path: '/api/v1/series/change',
    input: {
      studio_id: 'stu_1',
      series_id: 'ser_2',
      from: '2027-01-07',
      repeats: old.repeats,
      plan: old.plan,
      shift_days: -2,
      version: 1,
    },
  });
});
