import { afterAll, describe, expect, it } from 'vitest';
import { notInList, Plans } from './long-reads.ts';

const plans = new Plans([
  {
    name: 'first',
    sql: `CREATE TABLE bookings (booking_id TEXT PRIMARY KEY, person_id TEXT, state TEXT) STRICT;
      CREATE INDEX by_person ON bookings (person_id, state);
      CREATE INDEX by_state ON bookings (state, booking_id);
      CREATE TABLE events (note TEXT, at INTEGER) STRICT;
      CREATE TABLE studios (studio_id TEXT PRIMARY KEY, name TEXT) STRICT;`,
  },
]);
afterAll(() => {
  plans.close();
});

const reads = (sqlite: string, place = 'repos::some::WHERE') =>
  plans.longReads([{ place, sqlite, postgres: sqlite, is_step: false }]);

describe('which statements read a large table', () => {
  it.each([
    ['SELECT * FROM bookings', 'bookings | scan'],
    ['SELECT count(*) FROM bookings AS b WHERE b.state > 1', 'bookings | state>?'],
    ["DELETE FROM bookings WHERE state = 'booked'", 'bookings | state=?'],
    ['UPDATE bookings SET person_id = 1 WHERE lower(person_id) = ?', 'bookings | scan'],
    ['SELECT 1 FROM studios JOIN bookings AS b ON b.person_id || 1 = name', 'bookings | scan'],
    ['SELECT 1 FROM studios, bookings', 'bookings | scan'],
    ['SELECT 1 FROM studios s, bookings b', 'bookings | scan'],
    ['SELECT 1 FROM studios CROSS JOIN events AS b ON b.note = name', 'events | scan for an index'],
  ])('%s', (sql, read) => {
    const found = reads(sql).map((line) => line.replace(/scan of \w+/, 'scan'));
    expect(found).toContain(`repos::some::WHERE | ${read}`);
  });

  it.each([
    'SELECT * FROM studios',
    'SELECT * FROM bookings WHERE booking_id = ?',
    "SELECT * FROM bookings WHERE person_id = ? AND state = 'booked'",
    'SELECT 1 FROM studios, bookings WHERE booking_id = name',
    "SELECT * FROM bookings WHERE state = 'booked' AND booking_id > ?",
  ])('not %s', (sql) => {
    expect(reads(sql)).toEqual([]);
  });

  it('a restore may take its time', () => {
    expect(reads('SELECT * FROM bookings', 'replace::today::ALL')).toEqual([]);
  });
});

describe('the list of those that do', () => {
  it('has each of them, nothing else, and no more than it may', () => {
    expect(notInList(['a | t | scan'], '# Why\na | t | scan\n', 1)).toEqual([]);
    expect(notInList(['a | t | scan'], '', 1)).toEqual([expect.stringContaining('Use an index')]);
    expect(notInList([], 'a | t | scan\n', 1)).toEqual([expect.stringContaining('is short now')]);
    expect(notInList(['a', 'b'], 'a\nb\n', 1)).toEqual([
      'the list has 2 lines, and at most 1 may be',
    ]);
  });

  it('takes a scan for the same, whichever index SQLite goes through', () => {
    expect(notInList(['a | t | scan'], 'a | t | scan of by_state\n', 1)).toEqual([]);
    expect(notInList(['a | t | scan of by_state'], 'a | t | scan\n', 1)).toEqual([]);
    expect(notInList(['a | t | scan for an index'], 'a | t | scan\n', 1)).toHaveLength(2);
  });

  it('reports a second read of the same table, and the one without an exact pair', () => {
    expect(notInList(['a | t | scan', 'a | t | scan'], 'a | t | scan\n', 2)).toEqual([
      'a | t | scan: reads a large table. Use an index, or a part at a time',
    ]);
    expect(notInList(['a | t | scan', 'a | t | scan of by_state'], 'a | t | scan\n', 2)).toEqual([
      expect.stringContaining('a | t | scan of by_state: reads a large table'),
    ]);
  });

  it('reports a listed read of which one is gone, and pairs exact matches first', () => {
    expect(notInList(['a | t | scan'], 'a | t | scan\na | t | scan of by_state\n', 2)).toEqual([
      expect.stringContaining('a | t | scan of by_state: is short now'),
    ]);
  });

  it('takes different index names when the numbers agree', () => {
    expect(
      notInList(
        ['a | t | scan of by_state', 'a | t | scan of by_person'],
        'a | t | scan\na | t | scan of other\n',
        2,
      ),
    ).toEqual([]);
  });
});
