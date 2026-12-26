/** Small letters without accents, so that "pequeno" finds "Pequeño". */
const plain = (text: string): string =>
  text.normalize('NFD').replaceAll(/\p{M}/gu, '').toLowerCase();

/** Whether every word that was typed, with or without commas between them, is somewhere in these texts. */
export function isFound(typed: string, texts: readonly string[]): boolean {
  const all = plain(texts.join('\n'));
  return plain(typed)
    .split(/[\s,]+/)
    .every((word) => all.includes(word));
}

/** What stands between commas, without the empty ones. */
export const parted = (text: string): string[] =>
  text
    // One form for each accent, so that the same word is the same tag.
    .normalize('NFC')
    .split(',')
    .map((one) => one.trim())
    .filter((one) => one !== '');
