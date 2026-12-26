/** The list with one more, right before another, or at the end when that one is not there. */
export function putBefore<T>(items: readonly T[], one: T, before: (item: T) => boolean): T[] {
  const at = items.findIndex(before);
  const place = at === -1 ? items.length : at;
  return [...items.slice(0, place), one, ...items.slice(place)];
}

/** The list with the one at this place one place earlier. */
export function earlier<T>(items: readonly T[], at: number): T[] {
  const [one, others] = [items.slice(at, at + 1), items.filter((_, place) => place !== at)];
  const place = Math.max(at - 1, 0);
  return [...others.slice(0, place), ...one, ...others.slice(place)];
}
