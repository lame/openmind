/** Fills in what is in braces. What has no value is left out. */
export const fill = (
  sentence: string,
  facts: Readonly<Record<string, string | number | undefined>>,
): string => sentence.replaceAll(/\{(\w+)\}/g, (_, name: string) => String(facts[name] ?? ''));
