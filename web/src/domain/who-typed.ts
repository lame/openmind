/** What someone typed to find a person, read as the beginning of a record of their own. */
export interface WhoTyped {
  readonly given: string;
  readonly family: string;
  readonly email: string;
  readonly phone: string;
}

const isPhone = (text: string): boolean => /^[+\d][\d\s().-]*$/.test(text);
const asName = (word: string): string => word.slice(0, 1).toLocaleUpperCase() + word.slice(1);

/** An address and a number are easy to tell. All else is a name, and its first word the given one. */
export function whoTyped(typed: string): WhoTyped {
  const nobody = { given: '', family: '', email: '', phone: '' };
  const text = typed.trim();
  if (text.includes('@')) {
    return { ...nobody, email: text };
  }
  if (isPhone(text)) {
    return { ...nobody, phone: text };
  }
  const [given = '', ...family] = text.split(/\s+/);
  return { ...nobody, given: asName(given), family: family.map(asName).join(' ') };
}
