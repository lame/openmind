export const PARTS = ['visits', 'purchases', 'notes', 'about', 'account'] as const;
/** What of a client is open below the summary. */
export type Part = (typeof PARTS)[number];

/** The address holds it, so a part can be opened, reloaded and kept as a favorite. */
export interface ClientPlace {
  readonly part?: Part | undefined;
}

/** Without a part, or with one that there is not, it is the first. */
export const readClientPlace = (search: Record<string, unknown>): ClientPlace => ({
  // Said also when there is none, because the router keeps what is not named here. The last one counts
  // if it comes twice.
  part: PARTS.find((one) => one === [search['part']].flat().at(-1)),
});
