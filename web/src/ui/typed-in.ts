/** What a list to pick from showed at first. Without a choice it knows, a browser shows the first. */
const firstPick = ({ options, dataset }: HTMLSelectElement): string | undefined => {
  const all = [...options].map(({ value }) => value);
  return all.find((value) => value === dataset['first']) ?? all[0];
};

function isChanged(field: Element): boolean {
  if (field instanceof HTMLSelectElement) {
    return field.options.length > 0 && field.value !== firstPick(field);
  }
  if (field instanceof HTMLTextAreaElement) {
    return field.value !== field.defaultValue;
  }
  if (!(field instanceof HTMLInputElement) || field.type === 'search') {
    return false;
  }
  return field.type === 'checkbox' || field.type === 'radio'
    ? field.checked !== field.defaultChecked
    : field.value !== field.defaultValue;
}

/** Whether someone typed or chose something here that is not saved. What is searched for is not. */
export const hasTyped = (place: HTMLElement): boolean =>
  [...place.querySelectorAll('form:not([role="search"]) :is(input, select, textarea)')].some(
    isChanged,
  );
