type Channels = readonly [red: number, green: number, blue: number];

const BLACK: Channels = [0, 0, 0];
const WHITE: Channels = [255, 255, 255];
/** What WCAG 2.2 asks of ordinary text. */
const READABLE = 4.5;
const STEPS = 20;

function read(color: string): Channels | undefined {
  const found = /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})$/i.exec(color);
  const [, red = '', green = '', blue = ''] = found ?? [];
  return found === null ? undefined : [parseInt(red, 16), parseInt(green, 16), parseInt(blue, 16)];
}

const write = (channels: Channels): string =>
  `#${channels.map((one) => Math.round(one).toString(16).padStart(2, '0')).join('')}`;

function light([red, green, blue]: Channels): number {
  const part = (channel: number): number => {
    const share = channel / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue);
}

function contrast(one: Channels, other: Channels): number {
  const [low = 0, high = 0] = [light(one), light(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

const mixed = (from: Channels, to: Channels, share: number): Channels => [
  from[0] + (to[0] - from[0]) * share,
  from[1] + (to[1] - from[1]) * share,
  from[2] + (to[2] - from[2]) * share,
];

/** The colour itself where it can be read on the paper, otherwise the nearest shade that can. */
export function readableOn(color: string, paper: string): string | undefined {
  const [own, under] = [read(color), read(paper)];
  if (own === undefined || under === undefined) {
    return undefined;
  }
  const end = contrast(BLACK, under) > contrast(WHITE, under) ? BLACK : WHITE;
  const shades = Array.from({ length: STEPS + 1 }, (_, step) => mixed(own, end, step / STEPS));
  // Rounding a shade to whole channels changes it a little, so the written one is measured.
  return shades.map(write).find((shade) => contrast(read(shade) ?? under, under) >= READABLE);
}
