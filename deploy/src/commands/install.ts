import { type WorkerNow, type WorkerRef } from '../cloudflare.ts';
import type { Door, InstanceState } from '../door.ts';
import { loadRelease, loadVersion } from '../release-source.ts';
import type { Release } from '../release.ts';
import { httpBase, type Hosted } from '../settings.ts';
import { regionList } from '../near.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { notOpenmind, stateNow, type OpenmindNow } from './common.ts';
import { deployRelease, type Target } from './deploy-release.ts';

/** A new address needs a certificate before it answers. */
export const FIRST_ANSWER_MS = 300_000;

/** Options that install a release. */
export interface InstallOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly domain: string | undefined;
  /** The person knows that the domain leads elsewhere, and wants it for Openmind. */
  readonly take_address: boolean;
  /** The region in which the database of a new instance is made. */
  readonly near: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
}

export interface InstallContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly options: InstallOptions;
  /** The file of --release, already checked. */
  readonly given: Release | null;
  /** The root secret of --root-secret, already checked. */
  readonly root: string | null;
}

export interface Installed {
  readonly hosted: Hosted;
  readonly release: string;
  readonly was_deployed: boolean;
}

export function dayOf(world: World): string {
  return new Date(world.now()).toISOString().slice(0, 10);
}

export function printRecoverySheet(
  world: World,
  address: string,
  rootSecret: string,
  extra: readonly string[] = [],
): void {
  world.say('--- Recovery sheet: keep this somewhere safe ---');
  world.say(`Address: ${httpBase(address)}`);
  world.say(`Root secret: ${rootSecret}`);
  world.say(`Day: ${dayOf(world)}`);
  for (const line of extra) {
    world.say(line);
  }
  world.say('Without this root secret, no backup opens. Keep it somewhere safe.');
  world.say('--- End of recovery sheet ---');
}

/** Said when a new address did not answer in time. `again` is the command that goes on. */
export function notYet(address: string, again: string): string {
  return `The instance does not answer at ${httpBase(address)} yet. A new address can take a while. If it opens on a phone without Wi-Fi, all is well, and only your network still remembers that there was nothing, for up to half an hour. Run npx openmind-host ${again} again after that.`;
}

const LOOK = 'Choose another address, or look at Cloudflare under DNS what it is for.';
export const TAKE_IT =
  'If you want Openmind there instead, run the same command again with --take-address.';
/** A studio that moves still works at its old address, until the last step. */
export const NEVER_THE_OLD_ONE =
  'Never take the address where the old studio still works: it would be gone before the move. Only if nothing needs this address any more, run the same command again with --take-address.';

/**
 * Cloudflare makes the database near whoever asks first, and never moves it. That can be a stranger's program
 * on another continent, because those open each new address within minutes. So a person says where it belongs.
 */
export function checkNear(ctx: InstallContext, now: WorkerNow): void {
  if (now.kind !== 'none' && ctx.options.near !== undefined) {
    ctx.world.say('The database has its place already, so --near changes nothing.');
  }
  if (now.kind === 'none' && ctx.options.near === undefined) {
    throw new Stopped(
      `Say where most of the studio's people are, because the database is made there, or as near as Cloudflare can, and cannot be moved later. Nothing was changed. Run the same command again with --near and one of these:\n${regionList()}`,
    );
  }
}

/**
 * Wrangler replaces what is at a domain without a question when no person sits at it: the record, and also
 * the domain of another Worker. So a domain that leads somewhere is taken only when a person says so.
 * An Openmind that is repaired goes to the address it had, without this.
 */
export async function checkDomain(
  ctx: InstallContext,
  now: WorkerNow,
  otherwise: string,
): Promise<void> {
  const { domain, take_address: isWanted } = ctx.options;
  const isOurs = now.kind === 'openmind' && now.hosted.domain === domain;
  if (domain === undefined || isWanted || isOurs) {
    return;
  }
  ctx.world.say(`Looking whether the address ${domain} is free.`);
  const use = await ctx.world.leads_somewhere(domain);
  if (use === 'taken') {
    throw new Stopped(
      `The address ${domain} leads somewhere already, and installing would replace that. Nothing was changed. ${LOOK} ${otherwise}`,
    );
  }
  if (use === 'unknown') {
    throw new Stopped(
      `No name server can be asked from here whether the address ${domain} is in use, and installing would replace what is there. Nothing was changed. Try from another network, or look at Cloudflare under DNS. If nothing is there, run the same command again with --take-address.`,
    );
  }
}

/** Deploys once more when only the first deploy tells the address. */
export async function deployKnowingAddress(
  ctx: InstallContext,
  release: Release,
  { hosted, near }: Target,
): Promise<Installed> {
  const { world, ref } = ctx;
  const { version } = release.manifest;
  const ran = await deployRelease(world, ref, release, { hosted, near });
  if (hosted.address !== '') {
    return { hosted, release: version, was_deployed: true };
  }
  const address = ran.deployed_to[0] ?? '';
  if (address === '') {
    throw new Stopped(
      'Cloudflare did not say the address of the new Worker. Run npx openmind-host create again to finish it.',
    );
  }
  const known = { ...hosted, address };
  await deployRelease(world, ref, release, { hosted: known, near });
  return { hosted: known, release: version, was_deployed: true };
}

/** The release that runs, to install it once more. A newer one needs a backup first: upgrade. */
export async function sameRelease(ctx: InstallContext, version: string | null): Promise<Release> {
  if (version === null) {
    throw new Stopped(
      'The running release did not say its version, so it cannot be installed again. Run npx openmind-host doctor.',
    );
  }
  if (ctx.given === null) {
    return await loadVersion(ctx.world, version, ctx.options.trust);
  }
  const given = ctx.given.manifest.version;
  if (given !== version) {
    throw new Stopped(
      `Release ${version} runs here and has to be installed again, but the file holds release ${given}. Give the file of release ${version}, or leave --release away.`,
    );
  }
  return ctx.given;
}

export function withDomain(world: World, hosted: Hosted, domain: string | undefined): Hosted {
  if (domain === undefined || domain === hosted.domain) {
    return hosted.domain === null ? hosted : { ...hosted, address: hosted.domain };
  }
  if (hosted.previous !== null) {
    world.say(
      `The address becomes ${domain}. Release ${hosted.previous.release} only knows the old address, so you cannot go back to it any more.`,
    );
  }
  return { ...hosted, address: domain, domain, previous: null };
}

export async function installed(ctx: InstallContext, now: WorkerNow): Promise<Installed> {
  if (now.kind === 'none') {
    const release = ctx.given ?? (await loadRelease(ctx.world, ctx.options));
    const domain = ctx.options.domain ?? null;
    const bucket = bucketOf(ctx, now);
    return await deployKnowingAddress(ctx, release, {
      hosted: { address: domain ?? '', domain, bucket, previous: null },
      near: ctx.options.near,
    });
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ctx.ref.name);
  }
  const hosted = withDomain(ctx.world, now.hosted, ctx.options.domain);
  if (hosted.address === '' || hosted.domain !== now.hosted.domain) {
    return await deployKnowingAddress(ctx, await sameRelease(ctx, now.release), { hosted });
  }
  return { hosted, release: now.release ?? 'an unknown release', was_deployed: false };
}

export function bucketOf(ctx: InstallContext, now: WorkerNow): string {
  return now.kind === 'openmind' ? now.hosted.bucket : `${ctx.options.name}-files`;
}

export function checkState(state: InstanceState): void {
  if (state.database !== 'ready') {
    throw new Stopped(
      `The database did not open: ${state.fault ?? 'it gave no reason.'} Nothing was changed. Run npx openmind-host go-back to return to the release before, or upgrade to install a newer one.`,
    );
  }
  if (state.is_set_up !== false && !state.has_root_key) {
    throw new Stopped(
      'This instance already has data, and only its old root secret opens that data. Put ROOT_SECRET back from your recovery sheet in the Cloudflare dashboard under the Worker settings, then run the command again. Never make a new root secret for an instance with data.',
    );
  }
}

/** Installs what runs once more, if it does not answer. That repairs a lost address or bucket. */
export async function repaired(
  ctx: InstallContext,
  door: Door,
  now: WorkerNow,
  done: Installed,
): Promise<Installed> {
  if (done.was_deployed || (await stateNow(door)) !== null) {
    return done;
  }
  const running: OpenmindNow | null = now.kind === 'openmind' ? now : null;
  const release = await sameRelease(ctx, running?.release ?? null);
  ctx.world.say(`The instance does not answer, so release ${done.release} is installed again.`);
  return await deployKnowingAddress(ctx, release, { hosted: done.hosted });
}
