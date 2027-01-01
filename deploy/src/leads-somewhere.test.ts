import { describe, expect, it } from 'vitest';
import { leadsSomewhere, type Names } from './leads-somewhere.ts';

type Said = 'leads' | 'empty' | 'silent';

/** Zones with what their servers say about each host. What is not named is absent. */
function namesOf(
  zones: Readonly<Record<string, Readonly<Record<string, Said>>>>,
  more: { readonly here?: readonly string[]; readonly is_cut_off?: boolean } = {},
): { names: Names; asked: string[] } {
  const asked: string[] = [];
  const names: Names = {
    servers: async (zone) => {
      asked.push(zone);
      const other = more.is_cut_off === true ? 'silent' : 'none';
      return await Promise.resolve(zone in zones ? [zone] : other);
    },
    at: async ([server], host) => await Promise.resolve(zones[server ?? '']?.[host] ?? 'absent'),
    here: async (host) => {
      asked.push(`here: ${host}`);
      return await Promise.resolve(more.here?.includes(host) === true ? 'leads' : 'absent');
    },
  };
  return { names, asked };
}

describe('leadsSomewhere', () => {
  it('asks the domain above, and never the resolver about a name that is absent', async () => {
    const { names, asked } = namesOf({ 'example.com': {} });
    expect(await leadsSomewhere(names, 'book.example.com')).toBe('free');
    expect(asked).toEqual(['example.com']);
  });

  it('finds an address, also some levels below the domain', async () => {
    const { names } = namesOf({ 'example.com': { 'a.book.example.com': 'leads' } });
    expect(await leadsSomewhere(names, 'a.book.example.com')).toBe('taken');
  });

  it('finds the address of a domain itself', async () => {
    const { names } = namesOf({ 'example.com': { 'example.com': 'leads' } });
    expect(await leadsSomewhere(names, 'example.com')).toBe('taken');
    const uk = namesOf({
      'co.uk': { 'example.co.uk': 'empty' },
      'example.co.uk': { 'example.co.uk': 'leads' },
    });
    expect(await leadsSomewhere(uk.names, 'example.co.uk')).toBe('taken');
  });

  it('finds a name free that has only records for email, without the resolver', async () => {
    const { names, asked } = namesOf({ 'example.com': { 'book.example.com': 'empty' } });
    expect(await leadsSomewhere(names, 'book.example.com')).toBe('free');
    expect(asked).toEqual(['example.com', 'book.example.com']);
  });

  it('asks the resolver where the servers of the domain cannot be asked', async () => {
    const zones = {
      'example.com': { 'book.example.com': 'silent', 'new.example.com': 'silent' },
    } as const;
    const { names } = namesOf(zones, { here: ['book.example.com'] });
    expect(await leadsSomewhere(names, 'book.example.com')).toBe('taken');
    expect(await leadsSomewhere(names, 'new.example.com')).toBe('free');
  });

  it.each([true, false])('does not take silence for a free address (%s)', async (is_cut_off) => {
    const { names } = namesOf({}, { is_cut_off });
    expect(await leadsSomewhere(names, 'book.example.com')).toBe('unknown');
    expect(await leadsSomewhere(names, 'example.com')).toBe('unknown');
  });
});
