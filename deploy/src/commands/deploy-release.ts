import { join } from 'node:path';
import { configText, deploy, type WorkerRef } from '../cloudflare.ts';
import type { Release } from '../release.ts';
import { configFor, type Hosted } from '../settings.ts';
import type { Ran, World } from '../world.ts';

function configBytes(release: Release, name: string, hosted: Hosted, near?: string): Uint8Array {
  const config = configFor(release.manifest, {
    name,
    hosted,
    release: release.manifest.version,
    near,
  });
  return new TextEncoder().encode(configText(config));
}

/** What a deploy writes down about the instance. */
export interface Target {
  readonly hosted: Hosted;
  /** Only for a new instance: the region of its database. */
  readonly near?: string | undefined;
}

/** Writes the release and its config to a private folder and deploys them. */
export async function deployRelease(
  world: World,
  ref: WorkerRef,
  release: Release,
  { hosted, near }: Target,
): Promise<Ran> {
  const files = new Map(release.files);
  files.set('wrangler.json', configBytes(release, ref.name, hosted, near));
  return await world.unpacked(
    files,
    async (folder) => await deploy(world, ref, join(folder, 'wrangler.json')),
  );
}
