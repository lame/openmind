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
    // A browser counts each end of a line as one letter.
    return field.value !== field.defaultValue.replaceAll('\r\n', '\n');
  }
  if (!(field instanceof HTMLInputElement) || field.type === 'search') {
    return false;
  }
  if (field.type === 'checkbox' || field.type === 'radio') {
    return field.checked !== field.defaultChecked;
  }
  // A browser writes a colour in small letters.
  return field.type === 'color'
    ? field.value.toLowerCase() !== field.defaultValue.toLowerCase()
    : field.value !== field.defaultValue;
}

/** Whether someone typed or chose something here that is not saved. What is searched for is not. */
export const hasTyped = (place: HTMLElement): boolean =>
  [...place.querySelectorAll('form:not([role="search"]) :is(input, select, textarea)')].some(
    isChanged,
  );
