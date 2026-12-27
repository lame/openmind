export type AppLanguage = 'en' | 'es';

/** The first language of the reader that the app speaks. */
export function pickLanguage(wanted: readonly string[]): AppLanguage {
  const spoken = wanted.map((tag) => tag.toLowerCase().split('-')[0]);
  return spoken.find((tag) => tag === 'en' || tag === 'es') ?? 'en';
}
