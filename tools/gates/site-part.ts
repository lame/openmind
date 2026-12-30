type Fields = Record<string, unknown>;

const isFields = (value: unknown): value is Fields => typeof value === 'object' && value !== null;
const fieldsOf = (value: unknown): Fields => (isFields(value) ? value : {});

const SCHEMAS = '#/components/schemas/';

/** Every type that is named somewhere in `value`. */
function namesIn(value: unknown): string[] {
  if (!isFields(value)) {
    return [];
  }
  const { $ref: target, ...rest } = value;
  const own =
    typeof target === 'string' && target.startsWith(SCHEMAS) ? [target.slice(SCHEMAS.length)] : [];
  return [...own, ...Object.values(rest).flatMap(namesIn)];
}

/** The part of the API description that a studio's website may call, with only the types it needs. */
export function forSites(description: string): string {
  const api = fieldsOf(JSON.parse(description));
  const all = fieldsOf(fieldsOf(api['components'])['schemas']);
  const paths = Object.fromEntries(
    Object.entries(fieldsOf(api['paths'])).filter(([, methods]) =>
      Object.values(fieldsOf(methods)).some((one) => fieldsOf(one)['x-studio-sites'] === true),
    ),
  );
  const needed = new Set<string>();
  // Its server is told these, without a call.
  const left = [...namesIn(paths), 'PublicEvent'].filter((name) => name in all);
  for (let name = left.pop(); name !== undefined; name = left.pop()) {
    if (!needed.has(name)) {
      needed.add(name);
      left.push(...namesIn(all[name]));
    }
  }
  const schemas = Object.fromEntries(Object.entries(all).filter(([name]) => needed.has(name)));
  return JSON.stringify({ ...api, paths, components: { schemas } });
}
