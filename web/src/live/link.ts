/** What the address of the page says, after its `#`. No browser sends that to a server. */
export interface PageLink {
  readonly link: string;
  /** From the line under an email for whoever can't come. */
  readonly wantsToStop: boolean;
}

export function linkIn(hash: string): PageLink | null {
  const [link = '', ...more] = hash.replace(/^#/, '').split('&');
  return link === '' ? null : { link, wantsToStop: more.includes('stop=1') };
}

const MINUTE = 60_000;
const HOUR = 60;
const DAY = 24 * HOUR;

/** How long it is still: "2 days and 3 hours", "12 minutes". */
export function leftText(milliseconds: number, language: string): string {
  const minutes = Math.max(1, Math.floor(milliseconds / MINUTE));
  const parts: readonly (readonly [amount: number, unit: string])[] =
    minutes < DAY
      ? [
          [Math.floor(minutes / HOUR), 'hour'],
          [minutes % HOUR, 'minute'],
        ]
      : [
          [Math.floor(minutes / DAY), 'day'],
          [Math.floor((minutes % DAY) / HOUR), 'hour'],
        ];
  const said = parts
    .filter(([amount]) => amount > 0)
    .map(([amount, unit]) =>
      new Intl.NumberFormat(language, { style: 'unit', unit, unitDisplay: 'long' }).format(amount),
    );
  return new Intl.ListFormat(language, { type: 'conjunction' }).format(said);
}
