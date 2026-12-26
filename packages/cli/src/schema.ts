import { type Fields, fieldsOf, isFields, type Json, listOf, textOf, textsOf } from './json.ts';

/** The parts of a JSON schema that this program reads. Openmind itself checks all of it. */
const branches = (schema: Fields): readonly Fields[] =>
  ['oneOf', 'anyOf', 'allOf'].flatMap((name) => listOf(schema[name])).filter(isFields);

const typeOf = (value: Json) => (value === null ? 'null' : typeof value);

/** Every type that a value may have, such as `string` and `null`. */
export function typesOf(schema: Fields): ReadonlySet<string> {
  const own = typeof schema['type'] === 'string' ? [schema['type']] : textsOf(schema['type']);
  const fixed = [
    ...listOf(schema['enum']),
    ...(schema['const'] === undefined ? [] : [schema['const']]),
  ];
  const guessed = own.length > 0 ? own : fixed.map(typeOf);
  return new Set([...guessed, ...branches(schema).flatMap((one) => [...typesOf(one)])]);
}

/** The words that a value has to be one of. None if it is free. */
export function choicesOf(schema: Fields): readonly string[] {
  const own = [...textsOf(schema['enum']), textOf(schema['const'])].filter((word) => word !== '');
  return [...own, ...branches(schema).flatMap(choicesOf)];
}

export const requiredOf = (schema: Fields): readonly string[] => textsOf(schema['required']);

/** One field of an object, also where the object takes one of several forms. */
export function fieldOf(schema: Fields, name: string): Fields | undefined {
  const own = fieldsOf(schema['properties'])[name];
  if (isFields(own)) {
    return own;
  }
  const inside = branches(schema)
    .map((one) => fieldOf(one, name))
    .find((found) => found !== undefined);
  const others = schema['additionalProperties'];
  return inside ?? (isFields(others) ? others : undefined);
}

/** Whether the names inside are the caller's own, such as languages. */
export const isMap = (schema: Fields) =>
  isFields(schema['additionalProperties']) || branches(schema).some(isMap);

export const itemOf = (schema: Fields): Fields =>
  [schema, ...branches(schema)].map((one) => one['items']).find(isFields) ?? {};
