import type { Schemas } from '../../api/client.ts';

export type Place = Schemas['VariablePlace'];
export type Info = Schemas['VariableInfo'];
type Value = Schemas['VariableValue'];

const OF_TEST = 'test/';

/** What the server takes for a name: one part of a web address. */
export const isName = (name: string): boolean =>
  name.length <= 63 && /^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/.test(name);

/** As it stands in the address of the screen: nothing for live, `test`, or `test/pr-12`. */
export const placeIn = (text: string | undefined): Place => {
  if (text === 'test') {
    return { of: 'test' };
  }
  const name = text?.startsWith(OF_TEST) ? text.slice(OF_TEST.length) : '';
  return isName(name) ? { of: 'deployment', name } : { of: 'live' };
};

export const inAddress = (place: Place): { for?: string } => {
  switch (place.of) {
    case 'live':
      return {};
    case 'test':
      return { for: 'test' };
    case 'deployment':
      return { for: `${OF_TEST}${place.name}` };
  }
};

const isSame = (one: Place, other: Place): boolean => inAddress(one).for === inAddress(other).for;

export type InForce =
  | { readonly from: 'here' | 'tests'; readonly value: Value }
  | { readonly from: 'cloudflare'; readonly text: string | null }
  | { readonly from: 'nowhere' };

/**
 * What counts at a place, and who said so. A value that does not work counts for nothing, but if it
 * was set here, someone should see it.
 */
export function inForce(info: Info, place: Place): InForce {
  const set = (at: Place) => info.values.find((value) => isSame(value.place, at));
  const here = set(place);
  if (here !== undefined) {
    return { from: 'here', value: here };
  }
  const tests = place.of === 'deployment' ? set({ of: 'test' }) : undefined;
  if (tests !== undefined) {
    return { from: 'tests', value: tests };
  }
  // What a test deployment was given at Cloudflare is not known in the live one.
  return place.of === 'live' && info.given != null
    ? { from: 'cloudflare', text: info.given.value ?? null }
    : { from: 'nowhere' };
}
