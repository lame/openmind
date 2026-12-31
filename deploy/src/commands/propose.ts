import type { Release } from '../release.ts';
import { loadRelease } from '../release-source.ts';
import { keysPageOf, readReleaseKey, updatedFiles } from '../repository.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { WRANGLER_VERSION } from '../wrangler-version.ts';

export interface ProposeOptions {
  readonly folder: string;
  readonly release: string | undefined;
  readonly trust: readonly string[];
  readonly report: string | undefined;
}

function longestBackticks(text: string): number {
  let longest = 0;
  let run = 0;
  for (const char of text) {
    run = char === '`' ? run + 1 : 0;
    longest = Math.max(longest, run);
  }
  return longest;
}

function quotedNotes(notes: string): string {
  const fence = '`'.repeat(Math.max(3, longestBackticks(notes) + 1));
  const lines = notes
    .replaceAll('\r\n', '\n')
    .split('\n')
    .map((line) => (line === '' ? '>' : `> ${line}`));
  return [`> ${fence}`, ...lines, `> ${fence}`].join('\n');
}

function titleFor(release: Release): string {
  const security = release.manifest.is_security ? ' (security)' : '';
  return `Openmind ${release.manifest.version}${security}`;
}

/** The pull request body for a new release, with its notes kept as plain text. */
export function proposalReport(release: Release): string {
  return [
    titleFor(release),
    '',
    quotedNotes(release.manifest.notes),
    '',
    'Make a backup under Settings, Backups before merging.',
    '',
    'Merging this pull request deploys the new release.',
    '',
    "To go back, open Cloudflare's Deployments page, or revert this pull request.",
    '',
  ].join('\n');
}

function keysPageIn(files: ReadonlyMap<string, Uint8Array>): string {
  const bytes = files.get('package.json');
  if (bytes === undefined) {
    throw new Stopped(
      'This folder has no package.json. Restore it from the repository and try again. Nothing was changed.',
    );
  }
  return keysPageOf(bytes, 'package.json');
}

/** Writes a newer release into a copied repository and, when asked, its proposal text. */
export async function propose(world: World, options: ProposeOptions): Promise<number> {
  const current = world.read_folder(options.folder);
  const key = readReleaseKey(current);
  const keysPage = keysPageIn(current);
  const release = await loadRelease(world, {
    release: options.release,
    trust: options.trust,
    keys: [key],
  });
  const next = updatedFiles(current, release, {
    keys_page: keysPage,
    wrangler: WRANGLER_VERSION,
  });
  if (next === null) {
    world.say(`The folder already has release ${release.manifest.version}. Nothing to do.`);
    return 0;
  }
  world.write_folder(options.folder, next);
  world.say(`Updated the folder to release ${release.manifest.version}.`);
  if (options.report !== undefined) {
    world.write(options.report, new TextEncoder().encode(proposalReport(release)));
    world.say(`Wrote the proposal to ${options.report}.`);
  }
  return 0;
}
