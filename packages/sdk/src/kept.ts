/** Kept for this tab. */
export interface Kept {
  readonly token: string;
  /** The same after a renewal. Another one is another sign-in, maybe of someone else. */
  readonly session: string;
  /** `null` if the clock of this device can't tell. Then it is good until we refuse it. */
  readonly endsAt: number | null;
  readonly renews: boolean;
}

/** What someone who comes back from our page has to show. */
export interface Away {
  readonly state: string;
  readonly verifier: string;
}

const readJson = (text: string | null): unknown => {
  try {
    return text === null ? undefined : JSON.parse(text);
  } catch {
    return undefined;
  }
};
const isFields = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null;

export function readKept(text: string | null): Kept | undefined {
  const kept = readJson(text);
  if (!isFields(kept)) {
    return undefined;
  }
  const { token, session, endsAt, renews } = kept;
  return typeof token === 'string' && typeof session === 'string'
    ? {
        token,
        session,
        endsAt: typeof endsAt === 'number' ? endsAt : null,
        renews: renews === true,
      }
    : undefined;
}

export function readAway(text: string | null): Away | undefined {
  const away = readJson(text);
  if (!isFields(away)) {
    return undefined;
  }
  const { state, verifier } = away;
  return typeof state === 'string' && typeof verifier === 'string'
    ? { state, verifier }
    : undefined;
}
