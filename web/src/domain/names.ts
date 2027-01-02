/** One of the two names may be empty, or both. */
interface Named {
  readonly given_name: string;
  readonly family_name: string;
  readonly email?: string | null;
  readonly phone?: string | null;
}

/** Whoever only signed in with an email has no name yet, so how to reach them stands for it. */
export const fullName = ({ given_name, family_name, email, phone }: Named): string =>
  `${given_name} ${family_name}`.trim() || (email ?? phone ?? '');

interface NamedRecord {
  readonly details: { readonly given_name: string; readonly family_name?: string };
  readonly contacts: readonly {
    readonly main: boolean;
    readonly address:
      | { readonly type: 'email'; readonly email: string }
      | { readonly type: 'phone'; readonly phone: string };
  }[];
}

/** The same for a whole record, in which the addresses stand apart. */
export function nameOfRecord({ details, contacts }: NamedRecord): string {
  const main = contacts.filter((one) => one.main).map(({ address }) => address);
  return fullName({
    given_name: details.given_name,
    family_name: details.family_name ?? '',
    email: main.find((one) => one.type === 'email')?.email ?? null,
    phone: main.find((one) => one.type === 'phone')?.phone ?? null,
  });
}

/** The first letter of each of the two names. */
export const initials = (one: { given_name: string; family_name: string }): string =>
  [one.given_name, one.family_name]
    .map((name) => Array.from(name.trim())[0] ?? '')
    .join('')
    .toUpperCase();

/** The services that people may sign in with, as those call themselves. */
export const SERVICES = { google: 'Google', apple: 'Apple' } as const;
