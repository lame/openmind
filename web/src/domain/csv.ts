/** Spreadsheets run a cell that begins with one of these. */
const RUNS = /^[=+\-@\t\r]/;
/** Such as "-10.50", which has to stay a number. */
const AMOUNT = /^-\d+(\.\d+)?$/;

function cell(text: string): string {
  const tame = RUNS.test(text) && !AMOUNT.test(text) ? `'${text}` : text;
  return /[",;\r\n]/.test(tame) ? `"${tame.replaceAll('"', '""')}"` : tame;
}

/** A table as a file that every spreadsheet reads, with the mark that says how its letters are kept. */
export const csvOf = (rows: readonly (readonly string[])[]): string =>
  `\uFEFF${rows.map((row) => `${row.map(cell).join(',')}\r\n`).join('')}`;
