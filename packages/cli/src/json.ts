export type Json =
  null | boolean | number | string | readonly Json[] | { readonly [k: string]: Json };
export type Fields = Readonly<Record<string, Json>>;

export const isFields = (value: Json | undefined): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** What `JSON.parse` gives is always JSON, so this only tells the types so. */
const isJson = (value: unknown): value is Json => value !== undefined;

export const isList = (value: Json | undefined): value is readonly Json[] => Array.isArray(value);

/** `undefined` if it is no JSON. */
export function parse(text: string): Json | undefined {
  try {
    const value: unknown = JSON.parse(text);
    return isJson(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

export function fieldsOf(value: Json | undefined): Fields {
  return isFields(value) ? value : {};
}

export function textOf(value: Json | undefined): string {
  return typeof value === 'string' ? value : '';
}

export function listOf(value: Json | undefined): readonly Json[] {
  return isList(value) ? value : [];
}

export const textsOf = (value: Json | undefined): readonly string[] =>
  listOf(value).filter((one) => typeof one === 'string');
