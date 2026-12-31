import type { Release } from '../release.ts';
import { repositoryConfig } from '../settings.ts';
import type { Files } from '../tar.ts';
import {
  DEV_VARS_EXAMPLE,
  GITIGNORE,
  checkRepositoryOptions,
  encode,
  jsonBytes,
  packageFor,
  readmeFor,
  type RepositoryOptions,
} from './options.ts';
import { NEW_RELEASE_WORKFLOW } from './workflow.ts';

function comparePaths(a: string, b: string): number {
  if (a < b) {
    return -1;
  }
  return a > b ? 1 : 0;
}

/** The small public repository that Cloudflare's button copies for a release. */
export function repositoryFiles(release: Release, options: RepositoryOptions): Files {
  checkRepositoryOptions(options);
  const files = new Map<string, Uint8Array>(release.files);
  files.set('openmind/manifest.json', release.manifest_bytes);
  files.set('openmind/manifest.sig', encode(`${release.signature}\n`));
  files.set(
    'openmind/release-key.json',
    jsonBytes({ name: release.signed_by, public_key: release.public_key }),
  );
  files.set(
    'wrangler.jsonc',
    jsonBytes(repositoryConfig(release.manifest, release.manifest.version)),
  );
  files.set('package.json', jsonBytes(packageFor(options)));
  files.set('.dev.vars.example', encode(DEV_VARS_EXAMPLE));
  files.set('.gitignore', encode(GITIGNORE));
  files.set('README.md', encode(readmeFor(options)));
  files.set('.github/workflows/new-release.yml', encode(NEW_RELEASE_WORKFLOW));
  const sorted = [...files].sort(([a], [b]) => comparePaths(a, b));
  return new Map(sorted);
}
