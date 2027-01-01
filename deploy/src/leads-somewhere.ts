import { lookup, Resolver } from 'node:dns/promises';

/** What a host name leads to. `unknown` when nobody who could say was reached. */
export type Use = 'free' | 'taken' | 'unknown';

/** `empty` is a name that is there without an address, as one with records only for email. */
type Said = 'leads' | 'absent' | 'empty' | 'silent';

/** The questions this asks of name servers. */
export interface Names {
  /** The addresses of the servers that answer for a zone. `none` when the name is no zone of its own. */
  servers(zone: string): Promise<readonly string[] | 'none' | 'silent'>;
  /** What these servers themselves say about a host. */
  at(servers: readonly string[], host: string): Promise<Said>;
  /** What the computer's own resolver says. It may not tell `absent` from `silent`. */
  here(host: string): Promise<'leads' | 'absent'>;
}

/** The names above a host, nearest first, without the last one (`com`). */
function above(host: string): readonly string[] {
  const parts = host.split('.');
  return parts.slice(1, -1).map((_, at) => parts.slice(at + 1).join('.'));
}

interface Heard {
  readonly said: Said;
  /** Whether some zone was found, so that names are answered here at all. A proxy may say "no such name" to all. */
  readonly hears: boolean;
}

/** What the nearest zone above says. */
async function saidAbove(names: Names, host: string): Promise<Heard> {
  for (const zone of above(host)) {
    const servers = await names.servers(zone);
    if (typeof servers !== 'string') {
      return { said: await names.at(servers, host), hears: true };
    }
  }
  return { said: 'silent', hears: false };
}

/** What the servers of the host itself say, if it is a domain of its own, as example.com is. */
async function saidByItself(names: Names, host: string, heard: Heard): Promise<Heard> {
  const servers = await names.servers(host);
  if (servers === 'silent') {
    return { ...heard, said: 'silent' };
  }
  // When the zone above knows the name, and nobody else answers for it, it has no address.
  return servers === 'none' ? heard : { said: await names.at(servers, host), hears: true };
}

/**
 * Whether a host leads to some address already. It asks the servers of the domain directly, not the
 * computer's own resolver: that one, and the router behind it, would remember "no such address" for half an
 * hour or longer, and so hide the address that is made a moment later. Only in a network that lets nobody ask
 * those servers it asks the resolver after all, because replacing an address in use is worse than waiting.
 */
export async function leadsSomewhere(names: Names, host: string): Promise<Use> {
  let heard = await saidAbove(names, host);
  if (heard.said === 'empty' || heard.said === 'silent') {
    heard = await saidByItself(names, host, heard);
  }
  if (heard.said !== 'silent') {
    return heard.said === 'leads' ? 'taken' : 'free';
  }
  if ((await names.here(host)) === 'leads') {
    return 'taken';
  }
  return heard.hears ? 'free' : 'unknown';
}

const PATIENCE = { timeout: 2000, tries: 1 };
/** All say the same, and each that is silent costs the whole patience. */
const MOST_SERVERS = 3;

function codeOf(error: unknown): unknown {
  return error instanceof Error && 'code' in error ? error.code : undefined;
}

async function serversOf(zone: string): Promise<readonly string[] | 'none' | 'silent'> {
  const resolver = new Resolver();
  try {
    const found = await resolver.resolveNs(zone);
    const some = found.slice(0, MOST_SERVERS);
    const addresses = await Promise.allSettled(
      some.map(async (name) => await resolver.resolve4(name)),
    );
    return addresses.flatMap((one) => (one.status === 'fulfilled' ? one.value.slice(0, 1) : []));
  } catch (error) {
    const code = codeOf(error);
    return code === 'ENODATA' || code === 'ENOTFOUND' ? 'none' : 'silent';
  }
}

async function askedAt(servers: readonly string[], host: string): Promise<Said> {
  if (servers.length === 0) {
    return 'silent';
  }
  const resolver = new Resolver(PATIENCE);
  resolver.setServers(servers);
  // CNAME first: one that leads to a name that is gone is still a record that would be replaced.
  for (const kind of ['CNAME', 'A', 'AAAA'] as const) {
    try {
      await resolver.resolve(host, kind);
      return 'leads';
    } catch (error) {
      const code = codeOf(error);
      if (code !== 'ENODATA') {
        return code === 'ENOTFOUND' ? 'absent' : 'silent';
      }
    }
  }
  return 'empty';
}

async function saidHere(host: string): Promise<'leads' | 'absent'> {
  try {
    await lookup(host);
    return 'leads';
  } catch {
    return 'absent';
  }
}

export const realNames: Names = { servers: serversOf, at: askedAt, here: saidHere };
