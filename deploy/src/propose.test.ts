import { describe, expect, it } from 'vitest';
import { openRelease, type Release } from './release.ts';
import { makeRelease, OTHER_SEED, type BuiltRelease } from './release-fixture.ts';
import { repositoryFiles, type RepositoryOptions } from './repository.ts';
import { run } from './main.ts';
import { createFakeWorld, type FakeCloudflare } from './testing.ts';

const OPTIONS: RepositoryOptions = {
  repository: 'https://github.com/harbour-yoga/openmind-deploy',
  keys_page: 'https://book.example.com/openmind/keys.html',
  wrangler: '4.99.0',
};
const LATEST = 'https://api.github.com/repos/lame/openmind/releases/latest';
const ASSET = 'https://github.com/made-up/openmind.tar.gz';
const NOTES = '# Big news\n**Bold** and <script>alert("x")</script>\n- a list item\n```\ncode```';

function opened(built: BuiltRelease, name = 'test key'): Release {
  return openRelease(built.archive, [{ name, public_key: built.public_key }]);
}

function folderOf(release: Release): Map<string, Uint8Array> {
  return new Map(repositoryFiles(release, OPTIONS));
}

function publish(fake: FakeCloudflare, release: BuiltRelease): void {
  const version = release.manifest.version;
  fake.setHttp(LATEST, {
    status: 200,
    body: JSON.stringify({
      tag_name: `v${version}`,
      assets: [{ name: `openmind-${version}.tar.gz`, browser_download_url: ASSET }],
    }),
  });
  fake.setDownload(ASSET, release.archive);
}

function textAt(fake: FakeCloudflare, path: string): string {
  const bytes = fake.read(path);
  if (bytes === null) {
    throw new Error(`The test file ${path} is missing.`);
  }
  return new TextDecoder().decode(bytes);
}

const BASE = makeRelease({ version: '1.2.0', schema_version: 4 });
const NEW = makeRelease({
  version: '1.3.0',
  schema_version: 4,
  upgrades_from: '1.2.0',
  notes: NOTES,
});

describe('propose', () => {
  it('appears in help and needs --folder', async () => {
    const help = createFakeWorld();
    expect(await run(['--help'], help)).toBe(0);
    expect(help.lines.join('\n')).toContain('openmind-host propose --folder <path>');
    const missing = createFakeWorld();
    expect(await run(['propose'], missing)).toBe(2);
    expect(missing.lines.join('\n')).toContain('--folder');
  });

  it('writes a newer release into the folder and a proposal report with quoted notes', async () => {
    const fake = createFakeWorld();
    fake.setFolder('repo', folderOf(opened(BASE)));
    publish(fake, NEW);
    expect(await run(['propose', '--folder', 'repo', '--report', 'proposal.md'], fake)).toBe(0);
    const folder = fake.folder('repo');
    const manifest = folder.get('openmind/manifest.json');
    if (manifest === undefined) {
      throw new Error('The test folder has no manifest.');
    }
    expect(new TextDecoder().decode(manifest)).toContain('"version": "1.3.0"');
    expect(fake.wranglerCalls).toEqual([]);
    expect(fake.deployCount()).toBe(0);

    const report = textAt(fake, 'proposal.md');
    const lines = report.split('\n');
    expect(lines[0]).toBe('Openmind 1.3.0');
    expect(lines[1]).toBe('');
    expect(report).toContain('> # Big news');
    expect(report).toContain('> **Bold** and <script>alert("x")</script>');
    expect(report).toContain('> - a list item');
    expect(report).toContain('> ````');
    expect(lines.some((line) => line.startsWith('- '))).toBe(false);
    expect(report).toContain('Make a backup under Settings, Backups before merging.');
    expect(report).toContain('Merging this pull request deploys the new release.');
    expect(report).toContain("Cloudflare's Deployments page");
    expect(report).toContain('revert');
    expect(fake.lines.join('\n')).toContain('Updated the folder to release 1.3.0.');
  });

  it('marks a security release in the title', async () => {
    const fake = createFakeWorld();
    fake.setFolder('repo', folderOf(opened(BASE)));
    const secure = makeRelease({
      version: '1.4.0',
      schema_version: 4,
      upgrades_from: '1.2.0',
      is_security: true,
    });
    publish(fake, secure);
    expect(await run(['propose', '--folder', 'repo', '--report', 'proposal.md'], fake)).toBe(0);
    expect(textAt(fake, 'proposal.md').split('\n')[0]).toBe('Openmind 1.4.0 (security)');
  });

  it('does nothing and writes no report when the folder has the same version', async () => {
    const fake = createFakeWorld();
    const files = folderOf(opened(BASE));
    fake.setFolder('repo', files);
    publish(fake, BASE);
    expect(await run(['propose', '--folder', 'repo', '--report', 'proposal.md'], fake)).toBe(0);
    expect(fake.read('proposal.md')).toBeNull();
    expect(fake.folder('repo').get('openmind/release-key.json')).toEqual(
      files.get('openmind/release-key.json'),
    );
    expect(fake.lines.join('\n')).toContain('Nothing to do.');
  });

  it('refuses a release signed by another key even when --trust named it', async () => {
    const fake = createFakeWorld();
    const files = folderOf(opened(BASE));
    fake.setFolder('repo', files);
    const other = makeRelease({
      version: '1.3.0',
      schema_version: 4,
      upgrades_from: '1.2.0',
      seed: OTHER_SEED,
    });
    fake.setFile('release.tar.gz', other.archive);
    fake.setFile('trust.txt', other.public_key);
    expect(
      await run(
        ['propose', '--folder', 'repo', '--release', 'release.tar.gz', '--trust', 'trust.txt'],
        fake,
      ),
    ).toBe(1);
    expect(fake.lines.join('\n')).toContain('not signed by the key');
    expect(fake.folder('repo').get('openmind/manifest.json')).toEqual(
      files.get('openmind/manifest.json'),
    );
  });
});
