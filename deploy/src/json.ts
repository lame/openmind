/** A JSON value. */
export type Json = null | boolean | number | string | readonly Json[] | Fields;

/** A JSON object. */
export interface Fields {
  readonly [key: string]: Json;
}

const list = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : []);

/** True for an object from JSON, with every value also JSON. */
export function isFields(value: unknown): value is Fields {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return false;
  }
  return Object.values(value).every(isJson);
}

/** True for a JSON list, with every item also JSON. */
export function isList(value: unknown): value is readonly Json[] {
  if (!Array.isArray(value)) {
    return false;
  }
  return list(value).every(isJson);
}

function isJson(value: unknown): value is Json {
  if (value === null) {
    return true;
  }
  if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') {
    return true;
  }
  if (Array.isArray(value)) {
    return list(value).every(isJson);
  }
  return isFields(value);
}

/** Parses JSON text, or answers undefined when the text is no JSON. */
export function parseJson(text: string): Json | undefined {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return undefined;
  }
  return isJson(parsed) ? parsed : undefined;
}
