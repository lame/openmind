/** What the address says. Without `show` it is today. */
export interface SalesPlace {
  readonly studio?: string | undefined;
  readonly show?: 'unpaid' | 'all' | undefined;
  /** One day of all. */
  readonly day?: string | undefined;
  /** One month of all. */
  readonly month?: string | undefined;
  readonly search?: string | undefined;
  /** The number of the last sale of the page before. */
  readonly below?: number | undefined;
}
