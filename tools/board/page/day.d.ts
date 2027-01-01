export const DAY_MS: number;

export interface DayPiece {
  readonly kind: 'issue' | 'pull';
  readonly number: number;
  readonly title?: string;
  readonly url?: string;
  readonly at: string;
  readonly v01?: boolean;
  readonly epic?: string | null;
}

export interface DayBoard {
  readonly finished?: readonly DayPiece[];
  readonly opened?: readonly DayPiece[];
  readonly started?: readonly DayPiece[];
}

export interface DayGroup<T extends { readonly at: string }> {
  readonly key: string;
  readonly at: string;
  readonly pieces: readonly T[];
}

export function inLast24(at: string, nowMs: number): boolean;
export function last24<T extends { readonly at: string }>(
  pieces: readonly T[] | undefined,
  nowMs: number,
): readonly T[];
export function minuteKey(at: string): string;
export function groupByMinute<T extends { readonly at: string }>(
  pieces: readonly T[],
): readonly DayGroup<T>[];
export function checkWords(checks: readonly number[] | undefined): string;
export function stripV01(title: string): string;
export function localTime(ms: number): string;
export function dayStart(ms: number): number;
export function dayName(ms: number, nowMs: number): string;
export function dayTimeLabel(ms: number, nowMs: number): string;
export function sinceLabel(ms: number, nowMs: number): string;
export function daySignature(board: DayBoard, nowMs: number): string;
