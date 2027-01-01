import { isFields, isList, type Fields, type Json } from '../../deploy/src/json.ts';
import type { Risk } from './steps.ts';

// What the settings of a Worker may do to the databases that it has: docs/risky-steps.md.

interface Keeper {
  readonly name: string;
  /** Each binding, and the class that holds its data. */
  readonly classes: Readonly<Record<string, string>>;
  /** Where the code names its one object. Another name is another, empty object. */
  readonly object: readonly [string, string];
}

/** The Workers that keep data. Another name is another, empty Worker. */
export const KEEPERS: Readonly<Record<string, Keeper>> = {
  'crates/api/wrangler.jsonc': {
    name: 'openmind-api',
    classes: {
      COMPANY_STORE: 'CompanyStore',
      TRIAL_RESTORE: 'TrialDatabase',
      REPORTS_COPY: 'ReportsCopy',
    },
    object: ['crates/api/src/lib.rs', 'const COMPANY: &str = "company";'],
  },
  'crates/control/wrangler.jsonc': {
    name: 'openmind-control',
    classes: { CONTROL_ROOM: 'ControlRoom' },
    object: ['crates/control/src/lib.rs', 'const CONTROL: &str = "control";'],
  },
};

const KINDS: Readonly<Record<string, string>> = {
  deleted_classes: 'deletes all data of',
  renamed_classes: 'renames',
  transferred_classes: 'gives away',
  new_classes: 'keeps outside of SQLite',
};
const STATES: Readonly<Record<string, string>> = {
  deleted: 'deletes all data of',
  renamed: 'renames',
  transferred: 'gives away',
};

const nameOf = (one: Json): string => {
  const name = isFields(one) ? one['from'] : one;
  return typeof name === 'string' ? name : JSON.stringify(one);
};

/** Looks everywhere, because each environment may have settings of its own. */
function found(place: string, settings: Json): Risk[] {
  if (isList(settings)) {
    return settings.flatMap((one) => found(place, one));
  }
  if (!isFields(settings)) {
    return [];
  }
  return Object.entries(settings).flatMap(([key, value]) => {
    const kind = Object.hasOwn(KINDS, key) ? KINDS[key] : undefined;
    return kind !== undefined && isList(value)
      ? value.map((one) => ({ place, kind, what: nameOf(one) }))
      : [...exported(place, key, value), ...found(place, value)];
  });
}

/** The newer way to write the same: `exports` with a state for each class. */
function exported(place: string, name: string, value: Json): Risk[] {
  const state = isFields(value) && value['type'] === 'durable-object' ? value['state'] : undefined;
  const kind = typeof state === 'string' ? STATES[state] : undefined;
  return kind === undefined ? [] : [{ place, kind, what: name }];
}

function made(settings: Fields): string[] {
  const steps = settings['migrations'];
  const classes = isList(steps)
    ? steps.flatMap((step) => (isFields(step) ? step['new_sqlite_classes'] : null) ?? [])
    : [];
  const exports = settings['exports'];
  return [...classes.flat().map(nameOf), ...(isFields(exports) ? Object.keys(exports) : [])];
}

/** Looks at each environment too. A binding may point to another class, or into another Worker. */
function bound(keeper: Keeper, settings: Json): string[] {
  if (isList(settings)) {
    return settings.flatMap((one) => bound(keeper, one));
  }
  if (!isFields(settings)) {
    return [];
  }
  const { name, class_name, script_name } = settings;
  const binding = typeof name === 'string' ? name : '';
  const wanted = keeper.classes[binding];
  const isOther =
    class_name !== undefined &&
    wanted !== undefined &&
    (class_name !== wanted || script_name !== undefined);
  const inside = Object.values(settings).flatMap((value) => bound(keeper, value));
  return isOther ? [binding, ...inside] : inside;
}

/** All that is risky for the data in the settings of one Worker. */
export function risksInSettings(place: string, settings: Fields): Risk[] {
  const keeper = KEEPERS[place];
  const classes = made(settings);
  if (keeper === undefined) {
    return classes.map((what) => ({ place, kind: 'is not in KEEPERS, but has', what }));
  }
  const lost = Object.values(keeper.classes).filter((name) => !classes.includes(name));
  const isOther = settings['name'] !== keeper.name;
  return [
    ...found(place, settings),
    ...bound(keeper, settings).map((what) => ({ place, kind: 'has other data behind', what })),
    ...lost.map((what) => ({ place, kind: 'no longer makes', what })),
    ...(isOther ? [{ place, kind: 'is no longer called', what: keeper.name }] : []),
  ];
}
