/** The shape a network shows pictures in, as `core::social` has it. Widths are for a height of 100. */
type Frame =
  | { readonly type: 'feed'; readonly narrowest: number; readonly widest?: number | null }
  | { readonly type: 'screen' | 'player'; readonly width: number };

interface Sized {
  readonly width: number;
  readonly height: number;
}

/** Letters as people see them. An older browser takes an emoji made of several signs apart. */
const lettersOf = (text: string): Iterable<string> =>
  'Segmenter' in Intl ? segments(text) : Array.from(text);

/** One after the other, as only the first few of a long text are looked at. */
function* segments(text: string): Generator<string> {
  for (const { segment } of new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(
    text,
  )) {
    yield segment;
  }
}

/** About how many letters stand in a line on a phone. */
const LINE = 40;

/**
 * What shows before one taps "more". The networks also fold by lines, so a line that ends early
 * counts as a whole one.
 */
export function folded(
  text: string,
  most: number | null,
): { readonly shown: string; readonly isCut: boolean } {
  if (most === null) {
    return { shown: text, isCut: false };
  }
  let used = 0;
  let end = 0;
  for (const letter of lettersOf(text)) {
    used += letter.endsWith('\n') ? LINE - (used % LINE) : 1;
    if (used > most) {
      return { shown: text.slice(0, end).trimEnd(), isCut: true };
    }
    end += letter.length;
  }
  return { shown: text, isCut: false };
}

interface Rule {
  readonly kinds: 'pictures' | 'videos' | 'either';
  readonly least: number;
  readonly most: number;
}
export interface Misfit {
  readonly type: 'too_few_media' | 'too_many_media' | 'picture_not_possible' | 'video_not_possible';
  readonly facts: Readonly<Record<string, number>>;
}

const isVideo = ({ media_type }: { readonly media_type: string }): boolean =>
  media_type.startsWith('video/');

/** What a kind of post can show of the pictures and videos, and why not the others. */
export function fitting<T extends { readonly media_type: string }>(
  media: readonly T[],
  { kinds, least, most }: Rule,
): { readonly shown: readonly T[]; readonly misfits: readonly Misfit[] } {
  const now = media.length;
  const taken =
    kinds === 'either' ? media : media.filter((one) => isVideo(one) === (kinds === 'videos'));
  const misfits: Misfit[] = [
    ...(now < least ? [{ type: 'too_few_media', facts: { least, now } } as const] : []),
    ...(now > most ? [{ type: 'too_many_media', facts: { most, now } } as const] : []),
    ...(most === 0 ? [] : media).flatMap((one, at) =>
      taken.includes(one)
        ? []
        : [
            {
              type: isVideo(one) ? 'video_not_possible' : 'picture_not_possible',
              facts: { place: at + 1 },
            } as const,
          ],
    ),
  ];
  return { shown: taken.slice(0, most), misfits };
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

/** Also one written without its beginning, as in "example.com/book". An email address is none. */
const ADDRESS =
  /\bhttps?:\/\/|\bwww\.|(?<![@\w.-])(?:[\w-]+\.)+(?:(?:com|org|net|app|studio|yoga)\b(?!@)|[a-z]{2,}\/\w)/iu;

export const hasAddress = (text: string): boolean => ADDRESS.test(text);
