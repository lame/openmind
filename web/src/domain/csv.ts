/** Spreadsheets run a cell that begins with one of these. */
const RUNS = /^[=+\-@\t\r]/;
/** Not so a number, such as a phone or a price below zero. The import would lose it. */
const NUMBER = /^[+-][\d .()-]*$/;

/** As `line` in crates/core/src/import/csv.rs writes it. One list of cells tests both. */
function cell(text: string): string {
  const tame = RUNS.test(text) && !NUMBER.test(text) ? `'${text}` : text;
  const needsQuotes = /[",;\r\n\t]/.test(tame) || tame !== tame.trim();
  return needsQuotes ? `"${tame.replaceAll('"', '""')}"` : tame;
}

/** A table as a file that every spreadsheet reads, with the mark that says how its letters are kept. */
export const csvOf = (rows: readonly (readonly string[])[]): string =>
  `\uFEFF${rows.map((row) => `${row.map(cell).join(',')}\r\n`).join('')}`;
