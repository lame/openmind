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

/** Without the end that English and Spanish put on for more than one: "fees" is sought as "fee". */
const single = (word: string): string => word.replace(/(?<=...)e?s$/, '');

/**
 * Whether each word that was typed begins one of the words of these texts. For short texts that people do not
 * know by heart: "AI" finds no "waitlist", and "gift cards" finds "gift card".
 */
export function isMeant(typed: string, texts: readonly string[]): boolean {
  const words = plain(texts.join('\n')).split(/[^\p{L}\p{N}_]+/u);
  return plain(typed)
    .split(/[^\p{L}\p{N}_]+/u)
    .every((word) => words.some((one) => one.startsWith(single(word))));
}

/** What stands between commas, without the empty ones. */
export const parted = (text: string): string[] =>
  text
    // One form for each accent, so that the same word is the same tag.
    .normalize('NFC')
    .split(',')
    .map((one) => one.trim())
    .filter((one) => one !== '');
