import { type Fields, isFields, isList, type Json } from './json.ts';

/**
 * Takes out what could move the cursor or colour the screen. Clients choose their own names, so a
 * name must not be able to change what a person sees here.
 */
export const plain = (text: string) =>
  text.replace(/[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/g, ' ');

const isShort = (value: Json) =>
  !isFields(value) && !(isList(value) && value.some((one) => typeof one === 'object'));

function short(value: Json): string {
  if (value === null || (isList(value) && value.length === 0)) {
    return '-';
  }
  const text = isList(value) ? value.map(short).join(', ') : isFields(value) ? '' : String(value);
  return plain(text).replaceAll('\n', ' ');
}

const WIDEST = 40;

function table(rows: readonly Fields[]): readonly string[] {
  const names = [...new Set(rows.flatMap((row) => Object.keys(row)))];
  const lines = [names, ...rows.map((row) => names.map((name) => short(row[name] ?? null)))];
  const widths = names.map((_, at) => Math.max(...lines.map((line) => line[at]?.length ?? 0)));
  return lines.map((line) =>
    line
      .map((cell, at) => cell.padEnd(widths[at] ?? 0))
      .join('  ')
      .trimEnd(),
  );
}

const fitsTable = (rows: readonly Fields[]) =>
  rows.every((row) => Object.values(row).every((v) => isShort(v) && short(v).length <= WIDEST)) &&
  new Set(rows.flatMap((row) => Object.keys(row))).size <= 7;

function lines(value: Json): readonly string[] {
  if (isShort(value)) {
    return [short(value)];
  }
  if (isList(value)) {
    const rows = value.filter(isFields);
    return rows.length === value.length && fitsTable(rows)
      ? table(rows)
      : value.flatMap((one) =>
          lines(one).map((line, at) => (at === 0 ? `- ${line}` : `  ${line}`)),
        );
  }
  return isFields(value) ? Object.entries(value).flatMap(([name, one]) => field(name, one)) : [];
}

function field(name: string, value: Json): readonly string[] {
  const label = plain(name);
  return isShort(value)
    ? [`${label}: ${short(value)}`]
    : [`${label}:`, ...lines(value).map((line) => `  ${line}`)];
}

/** For a person. Programs get JSON. */
export const readable = (value: Json): string => lines(value).join('\n');

/** The same text for a program, but nothing in it can move the cursor of a terminal. */
export const asJson = (value: Json): string =>
  JSON.stringify(value).replace(
    /[\u007f-\u009f\u202a-\u202e\u2066-\u2069]/g,
    (one) => `\\u${one.charCodeAt(0).toString(16).padStart(4, '0')}`,
  );
