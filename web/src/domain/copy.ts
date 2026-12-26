/** The text for a reader: in their language, or in any of its kinds, or in the company's own. */
export function inLanguage<T>(
  copy: Readonly<Record<string, T>>,
  language: string,
  own: string | undefined,
): T | undefined {
  const base = (tag: string): string | undefined => tag.toLowerCase().split('-')[0];
  const near = Object.keys(copy).find((tag) => base(tag) === base(language));
  return copy[language] ?? copy[near ?? own ?? ''] ?? Object.values(copy)[0];
}
