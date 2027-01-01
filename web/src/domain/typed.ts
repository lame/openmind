/** What a person typed into a form, by the names of its fields. */
export interface Typed {
  text(name: string): string;
  /** With every space, as a password has them. */
  exact(name: string): string;
  /** `null` for a field that was left empty. */
  maybe(name: string): string | null;
  /** 0 for what is no number, which the server then refuses by name. */
  number(name: string): number;
  isOn(name: string): boolean;
  /** Every box that was ticked under one name. */
  all(name: string): string[];
}

export function typed(form: FormData): Typed {
  const texts = (name: string): string[] =>
    form.getAll(name).filter((value) => typeof value === 'string');
  const exact = (name: string): string => texts(name)[0] ?? '';
  const text = (name: string): string => exact(name).trim();
  return {
    text,
    exact,
    maybe: (name) => text(name) || null,
    number: (name) => {
      const number = Number(text(name));
      return Number.isSafeInteger(number) ? number : 0;
    },
    isOn: (name) => form.has(name),
    all: texts,
  };
}

/** The same for what was kept, by the names of the fields. */
export function typedBefore(answers: Readonly<Record<string, readonly string[]>>): Typed {
  const form = new FormData();
  for (const [name, all] of Object.entries(answers)) {
    for (const text of all) {
      form.append(name, text);
    }
  }
  return typed(form);
}
