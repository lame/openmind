/** The shape a network shows pictures in, as `core::social` has it. Widths are for a height of 100. */
type Frame =
  | { readonly type: 'feed'; readonly narrowest: number; readonly widest?: number | null }
  | { readonly type: 'screen' | 'player'; readonly width: number };

interface Sized {
  readonly width: number;
  readonly height: number;
}

const LETTERS = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** What shows before one taps "more". An emoji made of several signs is never cut in two. */
export function folded(
  text: string,
  most: number | null,
): { readonly shown: string; readonly isCut: boolean } {
  const letters = Array.from(LETTERS.segment(text), ({ segment }) => segment);
  return most === null || letters.length <= most
    ? { shown: text, isCut: false }
    : { shown: letters.slice(0, most).join('').trimEnd(), isCut: true };
}

const shapeOf = ({ width, height }: Sized): number => (100 * width) / height;

/** The width of the frame for a height of 100. In a row, the first one gives it to all. */
export function frameWidth(frame: Frame, first: Sized): number {
  return frame.type === 'feed'
    ? Math.min(Math.max(shapeOf(first), frame.narrowest), frame.widest ?? Infinity)
    : frame.width;
}

/** Rounding a picture to whole points changes its shape a little, and nobody sees that. */
const HARDLY = 1.02;

export function isCutIn(frame: Frame, width: number, medium: Sized): boolean {
  const shape = shapeOf(medium);
  return frame.type === 'feed' && Math.max(shape / width, width / shape) > HARDLY;
}

export const hasAddress = (text: string): boolean => /\bhttps?:\/\/|\bwww\./iu.test(text);
