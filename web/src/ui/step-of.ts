const stepOf = (field: Element | null | undefined): number | null => {
  const step = field?.closest('[data-step]')?.getAttribute('data-step');
  return step == null ? null : Number(step);
};

/** The step that the first field with a mistake is in. */
export const stepOfWrong = (form: HTMLFormElement): number | null =>
  stepOf(form.querySelector('[data-wrong]'));

/** Whether a field stands in a step, by its own name or that of what it is a part of. */
export const isInStep = (form: HTMLFormElement, step: number, name: string): boolean =>
  [...form.elements].some((field) => {
    const own = field.getAttribute('name') ?? '';
    return (own === name || own.startsWith(`${name}.`)) && stepOf(field) === step;
  });
