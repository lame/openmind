import { expect, it } from 'vitest';
import { tuesday, plan } from '../../testing/harbour-week.ts';
import type { StaffLine } from './columns.ts';
import { columnIdOf, layoutOf, shownSessions, type ColumnsInput } from './columns.ts';

const staff: readonly StaffLine[] = [
  { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', position: 1, published: true },
  { person_id: 'per_3', given_name: 'Ana', family_name: 'Ruiz', position: 2, published: true },
];
const rooms = [
  { room_id: 'rom_1', name: 'Blue room', location_id: 'loc_1', capacity: 10, version: 1 },
  { room_id: 'rom_2', name: 'Red room', location_id: 'loc_1', capacity: 8, version: 1 },
];
const days = ['2027-01-05'];
const base: ColumnsInput = {
  view: 'day',
  days,
  by: 'teacher',
  isNarrow: false,
  staff,
  rooms,
  teachers: [],
  sessions: [tuesday],
};

const session = (session_id: string, changes: Partial<typeof tuesday> = {}) => ({
  ...tuesday,
  session_id,
  ...changes,
});

it('gives a week one column for each day shown, and shows them in order', () => {
  const week = layoutOf({
    ...base,
    view: 'week',
    days: ['2027-01-04', '2027-01-05'],
  });
  expect(week.columns).toEqual([
    { id: 'day:2027-01-04', day: '2027-01-04', kind: 'day' },
    { id: 'day:2027-01-05', day: '2027-01-05', kind: 'day' },
  ]);
  expect(week.sessions).toEqual([tuesday]);
});

it('gives a narrow day one column, as when all are together', () => {
  expect(layoutOf({ ...base, isNarrow: true }).columns).toEqual([
    { id: 'day:2027-01-05', day: '2027-01-05', kind: 'day' },
  ]);
  expect(layoutOf({ ...base, by: 'one' }).columns).toEqual([
    { id: 'day:2027-01-05', day: '2027-01-05', kind: 'day' },
  ]);
});

it('gives each teacher a column, then one without a teacher and one out of the team', () => {
  const loose = session('ses_2', { plan: { ...plan, instructor_id: null } });
  const gone = session('ses_3', { plan: { ...plan, instructor_id: 'per_9' } });
  const sessions = [tuesday, loose, gone];
  const { columns, sessions: shown } = layoutOf({ ...base, sessions });
  expect(columns.map((one) => one.kind)).toEqual([
    'teacher',
    'teacher',
    'noTeacher',
    'otherTeacher',
  ]);
  expect(shown).toHaveLength(3);
  for (const one of shown) {
    expect(columnIdOf(one, columns)).toBeDefined();
  }
  expect(columnIdOf(loose, columns)).toBe('teacher:none');
  expect(columnIdOf(gone, columns)).toBe('teacher:other');
});

it('gives each room a column, then one without a room and one elsewhere', () => {
  const first = session('ses_1', { plan: { ...plan, room_id: 'rom_1' } });
  const loose = session('ses_2', { plan: { ...plan, room_id: null } });
  const elsewhere = session('ses_3', { plan: { ...plan, room_id: 'rom_9' } });
  const sessions = [first, loose, elsewhere];
  const { columns, sessions: shown } = layoutOf({ ...base, by: 'room', sessions });
  expect(columns.map((one) => one.kind)).toEqual(['room', 'room', 'noRoom', 'otherRoom']);
  for (const one of shown) {
    expect(columnIdOf(one, columns)).toBeDefined();
  }
  expect(columnIdOf(loose, columns)).toBe('room:none');
  expect(columnIdOf(elsewhere, columns)).toBe('room:other');
});

it('shows only the chosen teachers and the chosen room', () => {
  const other = session('ses_2', {
    plan: { ...plan, instructor_id: 'per_3', room_id: 'rom_2' },
  });
  expect(shownSessions([tuesday, other], ['per_2'], undefined)).toEqual([tuesday]);
  expect(shownSessions([tuesday, other], ['per_2', 'per_3'], undefined)).toEqual([tuesday, other]);
  expect(shownSessions([tuesday, other], [], 'rom_2')).toEqual([other]);
  const { columns } = layoutOf({
    ...base,
    teachers: ['per_3'],
    sessions: [tuesday, other],
  });
  expect(columns.map(({ who, kind }) => [kind, who])).toEqual([['teacher', 'per_3']]);
});

it('shows only the chosen room as its column', () => {
  const { columns } = layoutOf({ ...base, by: 'room', room: 'rom_2' });
  expect(columns).toEqual([{ id: 'room:rom_2', day: '2027-01-05', kind: 'room', room: 'rom_2' }]);
});
