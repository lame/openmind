/**
 * How large the made-up studio is. No real studio stands behind these numbers. They are a guess, with
 * its reason: a large studio with four rooms gives 40 classes a day for 20 people each, and half of its
 * places are taken. Over two years that is about 290,000 bookings, more than four times the studio that the
 * reports were measured with (docs/design/03-data-model.md). With ten visits for most people who ever
 * came, that is about 30,000 people on file.
 */
export interface Size {
  readonly studios: number;
  /** In all studios together. */
  readonly people: number;
  /** In each studio. */
  readonly classesADay: number;
  readonly days: number;
  /** How many came to each class. */
  readonly came: number;
}

export const LARGE_STUDIO: Size = {
  studios: 1,
  people: 30_000,
  classesADay: 40,
  days: 730,
  came: 10,
};

/** As many bookings as in docs/design/29-data-store.md, which calls that 20 studios over two years. */
export const LARGE_COMPANY: Size = {
  studios: 20,
  people: 100_000,
  classesADay: 9,
  days: 730,
  came: 10,
};

export const PLACES = 20;
/** The classes that everyone wants once booking opens: the evenings and the weekend of one week. */
export const WANTED_CLASSES = 12;
/** People who came to today's classes, and are checked in during the rush. */
export const TODAY_CLASSES = 24;
/** Visits on a pass. */
export const USES = 10;
/** The first people on file. They teach, and book nothing. */
export const TEACHERS = 1_000;
