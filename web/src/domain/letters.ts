/** How a network counts the length of a text. The server counts the same way, in `core::social`. */
export type Counting = 'characters' | 'utf16' | 'bytes' | 'emoji_as_bytes';

/** The blocks that hold emoji, and what joins or colors them. */
const EMOJI = /[\u{1f000}-\u{1faff}\u{2600}-\u{27bf}\u{2b00}-\u{2bff}\u{200d}\u{fe0f}]/u;

const bytes = (text: string): number => new TextEncoder().encode(text).length;

const LENGTHS: Readonly<Record<Counting, (text: string) => number>> = {
  characters: (text) => Array.from(text).length,
  utf16: (text) => text.length,
  bytes,
  emoji_as_bytes: (text) =>
    Array.from(text)
      .map((letter) => (EMOJI.test(letter) ? bytes(letter) : 1))
      .reduce((all, one) => all + one, 0),
};

export const lengthOf = (text: string, counting: Counting): number => LENGTHS[counting](text);

const TAGS = {
  '#': /(?<![\p{Alphabetic}\p{N}])#(?=[\p{Alphabetic}\p{N}_])/gu,
  '@': /(?<![\p{Alphabetic}\p{N}])@(?=[\p{Alphabetic}\p{N}_])/gu,
};

/** Words that begin with the sign. One inside a word, as in an email address, is none. */
export const tagsIn = (text: string, sign: '#' | '@'): number =>
  Array.from(text.matchAll(TAGS[sign])).length;
