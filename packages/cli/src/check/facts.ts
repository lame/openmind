import { fieldsOf, type Fields, type Json, listOf, textOf } from '../json.ts';
import { clockIn } from './reading.ts';

/** What is sold under a name, and what may stand beside it. */
export interface Priced {
  readonly names: readonly string[];
  readonly currency: string;
  /** In whole cents. The first is what everyone pays. */
  readonly amounts: readonly number[];
}

/** The classes of one name, as long as the schedule goes. */
export interface Timed {
  readonly names: readonly string[];
  /** When they begin and end, as moments. */
  readonly moments: ReadonlySet<number>;
  /** The same as minutes of the day, by the clock of their studio. */
  readonly clocks: ReadonlySet<number>;
}

export interface Facts {
  readonly priced: readonly Priced[];
  readonly timed: readonly Timed[];
  /** The time that the schedule tells about. */
  readonly from: number;
  readonly until: number;
}

const namesOf = (one: Fields) =>
  [
    ...new Set(
      Object.values(fieldsOf(one['copy'])).map((copy) => textOf(fieldsOf(copy)['name']).trim()),
    ),
  ].filter((name) => name !== '');

const itemsOf = (value: Json | undefined) => listOf(fieldsOf(value)['items']).map(fieldsOf);

const isAmount = (value: Json | undefined): value is number => typeof value === 'number';

/** How many months are paid at once. */
function monthsOf(every: Fields): number {
  const count = Number(every['count'] ?? 1);
  const each = { months: 1, years: 12 }[textOf(every['type'])] ?? 1 / count;
  return count * each;
}

/** A site may show the price with its tax, for one visit of several, or for one month of a year. */
function amountsOf(offer: Fields): readonly number[] {
  const terms = fieldsOf(offer['terms']);
  const rate = Number(offer['tax_rate_millionths'] ?? 0) / 1_000_000;
  const uses = Number(terms['uses'] ?? 1);
  const own = [offer['price'], offer['new_client_price']].filter(isAmount);
  const months = monthsOf(fieldsOf(terms['every']));
  const besides = Object.values(terms).filter(isAmount);
  const more = own.flatMap((price) => [
    Math.round(price * (1 + rate)),
    Math.round(price / uses),
    Math.floor(price / uses),
    Math.round(price / months),
    Math.floor(price / months),
  ]);
  return own.length === 0 ? [] : [...own, ...more, ...besides];
}

function timesOf(facts: Fields, schedules: readonly Fields[]): readonly Timed[] {
  const zones = new Map(
    itemsOf(facts['studios']).map((one) => [textOf(one['studio_id']), textOf(one['time_zone'])]),
  );
  const all = schedules.flatMap((schedule) =>
    listOf(schedule['sessions'])
      .map(fieldsOf)
      .map((session) => ({ session, zone: zones.get(textOf(schedule['studio_id'])) ?? 'UTC' })),
  );
  return itemsOf(facts['services']).map((service) => {
    const own = all.filter(({ session }) => session['service_id'] === service['service_id']);
    const moments = own.flatMap(({ session, zone }) => {
      const when = fieldsOf(session['when']);
      return [when['starts_at'], when['ends_at']].map((at) => ({
        moment: Date.parse(textOf(at)),
        zone,
      }));
    });
    return {
      names: namesOf(service),
      moments: new Set(moments.map(({ moment }) => moment)),
      clocks: new Set(moments.map(({ moment, zone }) => clockIn(moment, zone))),
    };
  });
}

/** From `/api/v1/public/snapshot`, which anyone may read. */
export function factsOf(snapshot: Fields): Facts {
  const facts = fieldsOf(snapshot['facts']);
  const schedules = listOf(snapshot['schedules']).map(fieldsOf);
  const days = schedules.flatMap((one) => [one['from'], one['to']]);
  const known = days.map((day) => Date.parse(textOf(day))).filter(Number.isFinite);
  return {
    priced: itemsOf(facts['products'])
      .map((offer) => ({
        names: namesOf(offer),
        currency: textOf(offer['currency']),
        amounts: amountsOf(offer),
      }))
      .filter(({ amounts }) => amounts.length > 0),
    timed: timesOf(facts, schedules).filter(({ moments }) => moments.size > 0),
    from: Math.min(...known),
    until: Math.max(...known),
  };
}
