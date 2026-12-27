import { join } from 'node:path';
import { configText, deploy, type WorkerRef } from '../cloudflare.ts';
import type { Release } from '../release.ts';
import { configFor, type Hosted } from '../settings.ts';
import type { Ran, World } from '../world.ts';

function configBytes(release: Release, name: string, hosted: Hosted): Uint8Array {
  const config = configFor(release.manifest, {
    name,
    hosted,
    release: release.manifest.version,
  });
  return new TextEncoder().encode(configText(config));
}

/** Writes the release and its config to a private folder and deploys them. */
export async function deployRelease(
  world: World,
  ref: WorkerRef,
  release: Release,
  hosted: Hosted,
): Promise<Ran> {
  const files = new Map(release.files);
  files.set('wrangler.json', configBytes(release, ref.name, hosted));
  return await world.unpacked(
    files,
    async (folder) => await deploy(world, ref, join(folder, 'wrangler.json')),
  );
}
