/** The plain variable of the Worker that says where its database is made. */
export const NEAR = 'NEAR';

/** The regions that Cloudflare knows, as `crates/api/src/settings.rs` has them too. */
export const REGIONS: Readonly<Record<string, string>> = {
  enam: 'the east of North America',
  wnam: 'the west of North America',
  sam: 'South America (Cloudflare has no place for databases there yet, and takes the nearest)',
  weur: 'western Europe',
  eeur: 'eastern Europe',
  apac: 'Asia and the Pacific',
  'apac-ne': 'Japan, Korea and around',
  'apac-se': 'Singapore, Indonesia and around',
  oc: 'Australia and New Zealand',
  afr: 'Africa (the same)',
  me: 'the Middle East (the same)',
};

export function isRegion(value: string): boolean {
  return Object.hasOwn(REGIONS, value);
}

/** One line for each region. */
export function regionList(): string {
  return Object.entries(REGIONS)
    .map(([region, where]) => `  ${region}  ${where}`)
    .join('\n');
}
