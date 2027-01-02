/** Someone's name as a whole. One of the two may be empty. */
export const fullName = (one: { given_name: string; family_name: string }): string =>
  `${one.given_name} ${one.family_name}`.trim();

/** The first letter of each of the two names. */
export const initials = (one: { given_name: string; family_name: string }): string =>
  [one.given_name, one.family_name]
    .map((name) => Array.from(name.trim())[0] ?? '')
    .join('')
    .toUpperCase();

/** The services that people may sign in with, as those call themselves. */
export const SERVICES = { google: 'Google', apple: 'Apple' } as const;
