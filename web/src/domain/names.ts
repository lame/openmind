/** Someone's name as a whole. One of the two may be empty. */
export const fullName = (one: { given_name: string; family_name: string }): string =>
  `${one.given_name} ${one.family_name}`.trim();

/** The services that people may sign in with, as those call themselves. */
export const SERVICES = { google: 'Google', apple: 'Apple' } as const;
