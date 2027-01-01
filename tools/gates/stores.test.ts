import { expect, it } from 'vitest';
import type { Fields } from '../../deploy/src/json.ts';
import { risksInSettings } from './stores.ts';

const PLACE = 'crates/control/wrangler.jsonc';
const GOOD: Fields = {
  name: 'openmind-control',
  migrations: [{ tag: 'v1', new_sqlite_classes: ['ControlRoom'] }],
};
const said = (settings: Fields, place = PLACE) =>
  risksInSettings(place, settings).map(({ kind, what }) => `${kind} ${what}`);

it('lets the settings be that keep the data', () => {
  expect(said(GOOD)).toEqual([]);
  const exports = { ControlRoom: { type: 'durable-object', storage: 'sqlite' } };
  expect(said({ name: 'openmind-control', exports })).toEqual([]);
  expect(said({ name: 'something-without-data' }, 'crates/front/wrangler.jsonc')).toEqual([]);
});

it.each<[string, Fields, string]>([
  ['deletes the class', { deleted_classes: ['ControlRoom'] }, 'deletes all data of ControlRoom'],
  ['renames it', { renamed_classes: [{ from: 'ControlRoom', to: 'Room' }] }, 'renames ControlRoom'],
  [
    'gives it to another Worker',
    { transferred_classes: [{ from: 'ControlRoom', from_script: 'other', to: 'Room' }] },
    'gives away ControlRoom',
  ],
  ['keeps one elsewhere', { new_classes: ['Notes'] }, 'keeps outside of SQLite Notes'],
])('sees a migration that %s', (_, migration, risk) => {
  const migrations = [
    { tag: 'v1', new_sqlite_classes: ['ControlRoom'] },
    { tag: 'v2', ...migration },
  ];
  expect(said({ ...GOOD, migrations })).toEqual([risk]);
  expect(said({ ...GOOD, env: { test: { migrations } } })).toEqual([risk]);
});

it('sees a binding that points elsewhere', () => {
  const points = (to: Fields) => ({
    ...GOOD,
    durable_objects: { bindings: [{ name: 'CONTROL_ROOM', class_name: 'ControlRoom', ...to }] },
  });
  expect(said(points({}))).toEqual([]);
  const risk = ['has other data behind CONTROL_ROOM'];
  expect(said(points({ class_name: 'Room' }))).toEqual(risk);
  expect(said(points({ script_name: 'other' }))).toEqual(risk);
});

it('sees the same in the newer way to write it', () => {
  const exports = { ControlRoom: { type: 'durable-object', state: 'deleted' } };
  expect(said({ name: 'openmind-control', exports })).toEqual(['deletes all data of ControlRoom']);
});

it('sees a Worker that would stand empty beside the one with the data', () => {
  expect(said({ ...GOOD, name: 'openmind-room' })).toEqual([
    'is no longer called openmind-control',
  ]);
  expect(said({ name: 'openmind-control' })).toEqual(['no longer makes ControlRoom']);
  expect(said(GOOD, 'crates/new/wrangler.jsonc')).toEqual([
    'is not in KEEPERS, but has ControlRoom',
  ]);
});
