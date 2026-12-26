/** What the payment box and the page around it say to each other. docs/design/19-site-interface.md */

/** From the box to the page. Sent only to the origin in the ticket. */
export type FromBox =
  | { v: 1; type: 'ready' }
  | { v: 1; type: 'height'; px: number }
  /** Do not close it now. */
  | { v: 1; type: 'busy'; busy: boolean }
  | { v: 1; type: 'declined'; tryAgain: boolean }
  /** Something happened. The page asks `/api/v1/checkout/check` what. */
  | { v: 1; type: 'look_now' }
  /** The form does not work in a frame here, so the page offers this address in its place. */
  | { v: 1; type: 'continue_outside'; url: string }
  | { v: 1; type: 'over' };

/** Values, never CSS. */
export interface BoxLook {
  readonly text: string;
  readonly background: string;
  readonly accent: string;
  /** In pixels. */
  readonly fontSize: number;
  readonly corner: number;
  readonly font: 'sans' | 'serif' | 'system';
  readonly labels: 'above' | 'inside';
}

/** From the page to the box. Everything else is ignored. */
export type ToBox =
  /** First. The box shows nothing before it. */
  | { v: 1; type: 'hello' }
  | { v: 1; type: 'look'; look: BoxLook }
  | { v: 1; type: 'language'; language: string };

type Fields = Readonly<Record<string, unknown>>;

const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null;
const isIn = (value: unknown, least: number, most: number): value is number =>
  typeof value === 'number' && value >= least && value <= most;
const oneOf = <T extends string>(all: readonly T[], value: unknown): T | undefined =>
  all.find((one) => one === value);
const color = (value: unknown): string | undefined =>
  typeof value === 'string' && /^#[\da-f]{6}$/i.test(value) ? value.toLowerCase() : undefined;

function readLook(look: unknown): BoxLook | undefined {
  if (!isFields(look)) {
    return undefined;
  }
  const { fontSize, corner } = look;
  const [text, background] = [color(look['text']), color(look['background'])];
  const accent = color(look['accent']);
  const font = oneOf(['sans', 'serif', 'system'], look['font']);
  const labels = oneOf(['above', 'inside'], look['labels']);
  const areColors = text !== undefined && background !== undefined && accent !== undefined;
  const areNames = font !== undefined && labels !== undefined;
  return areColors && areNames && isIn(fontSize, 12, 24) && isIn(corner, 0, 24)
    ? { text, background, accent, fontSize, corner, font, labels }
    : undefined;
}

/** What a page said, if it is something that the box knows. */
export function readToBox(message: unknown): ToBox | undefined {
  if (!isFields(message) || message['v'] !== 1) {
    return undefined;
  }
  const { type, language } = message;
  if (type === 'hello') {
    return { v: 1, type };
  }
  if (type === 'language' && typeof language === 'string') {
    return { v: 1, type, language };
  }
  const look = type === 'look' ? readLook(message['look']) : undefined;
  return look === undefined ? undefined : { v: 1, type: 'look', look };
}
