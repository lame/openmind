import { REGIONS } from '../near.ts';
import { isFields, parseJson, type Fields, type Json } from '../json.ts';
import { Stopped } from '../stopped.ts';

export interface RepositoryOptions {
  readonly repository: string;
  readonly keys_page: string;
  readonly wrangler: string;
}

export interface UpdateOptions {
  readonly keys_page: string;
  readonly wrangler: string;
  readonly repository?: string;
}

const MAIN_REPOSITORY = 'https://github.com/lame/openmind';
const ADDRESS = /^https:\/\/[^"'<>\s]+$/u;

export function encode(text: string): Uint8Array {
  return new TextEncoder().encode(text);
}

export function jsonBytes(value: Json): Uint8Array {
  return encode(`${JSON.stringify(value, null, 2)}\n`);
}

export function decode(bytes: Uint8Array, what: string): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    throw new Stopped(`${what} is not valid text.`);
  }
}

function isAddress(value: string): boolean {
  return ADDRESS.test(value);
}

function checkAddress(value: string, what: string): void {
  if (!isAddress(value)) {
    throw new Stopped(
      `The ${what} address must start with https:// and hold no quotes, spaces or angle brackets.`,
    );
  }
}

export function checkRepositoryOptions(options: RepositoryOptions): void {
  checkAddress(options.repository, 'repository');
  checkAddress(options.keys_page, 'keys page');
  if (options.wrangler.trim() === '') {
    throw new Stopped(
      'The wrangler version is empty. Give the version that deploy/package.json pins.',
    );
  }
}

export function checkUpdateOptions(options: UpdateOptions): void {
  if (options.repository !== undefined) {
    checkAddress(options.repository, 'repository');
  }
  checkAddress(options.keys_page, 'keys page');
  if (options.wrangler.trim() === '') {
    throw new Stopped(
      'The wrangler version is empty. Give the version that deploy/package.json pins.',
    );
  }
}

export function bindingsFor(keysPage: string): Fields {
  const link = `[the keys page](${keysPage})`;
  return {
    ROOT_SECRET: {
      description: `Make it on ${link}. Never change ROOT_SECRET later. Keep the recovery sheet.`,
    },
    SETUP_CODE: {
      description: `Make it on ${link}. It opens the first set-up, once.`,
    },
    NEAR: {
      description: `Where most of the studio's people are. The database is made there, and cannot be moved later. One of: ${Object.keys(REGIONS).join(', ')}. For example \`enam\` is the east of North America, \`wnam\` the west, and \`weur\` western Europe.`,
    },
    FILES: {
      description: 'The bucket holds backups and pictures. Cloudflare creates it for you.',
    },
  };
}

export function packageFor(options: {
  readonly keys_page: string;
  readonly wrangler: string;
}): Fields {
  return {
    name: 'openmind',
    private: true,
    scripts: { deploy: 'wrangler deploy' },
    devDependencies: { wrangler: options.wrangler },
    cloudflare: { bindings: bindingsFor(options.keys_page) },
  };
}

function readmeButtons(repository: string): string {
  const address = `https://deploy.workers.cloudflare.com/?url=${encodeURIComponent(repository)}`;
  return `[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](${address})`;
}

export function readmeFor(options: RepositoryOptions): string {
  const guide = `${MAIN_REPOSITORY}/blob/main/docs/guide/host-it-yourself.md`;
  return [
    '# Openmind',
    '',
    'This repository holds one Openmind release and the settings that Cloudflare needs to run it in your own account. You do not need to write code.',
    '',
    readmeButtons(options.repository),
    '',
    '## Before you start',
    '',
    'You need a Cloudflare account on the Workers Paid plan, with R2 turned on, and a GitHub account. Cloudflare charges you directly.',
    '',
    '## Install it',
    '',
    `1. Open ${options.keys_page} first, and save the recovery sheet.`,
    "2. Press the button above. Cloudflare copies this repository to your GitHub account and asks for ROOT_SECRET and SETUP_CODE. Paste both. For NEAR, type the region where most of the studio's people are: the text beside it says which there are.",
    '3. Wait for the first deploy to finish.',
    '4. Open the address that Cloudflare gives you, add /set-up at the end, and enter the set-up code.',
    '',
    'After Cloudflare copies this repository to your GitHub account, make the copy **private** in its Settings.',
    '',
    '## New releases',
    '',
    'A workflow in this repository checks for a new release once a day and opens a pull request with the new files and the notes of the release. Make a backup under Settings, then Backups, before you merge. Merging deploys the new release.',
    '',
    'If the workflow cannot open pull requests, it opens an issue instead. To let it open pull requests, turn on Allow GitHub Actions to create and approve pull requests in Settings, then Actions, then General of your copy.',
    '',
    'On GitLab no proposals come. To take a new release there, clone this repository, run npx openmind-host@latest propose --folder . and merge what it changes.',
    '',
    `The full guide is [Host Openmind yourself](${guide}).`,
    '',
  ].join('\n');
}

export const DEV_VARS_EXAMPLE = [
  '# The root secret from the keys page. Every backup is locked with it. Never change it later.',
  'ROOT_SECRET=',
  '# The set-up code from the keys page. It opens the first set-up, once.',
  'SETUP_CODE=',
  '',
].join('\n');

export const GITIGNORE = ['node_modules', '.dev.vars', '.wrangler', ''].join('\n');

export function keysPageOf(bytes: Uint8Array, what: string): string {
  const parsed = parseJson(decode(bytes, what));
  if (!isFields(parsed)) {
    throw new Stopped(`${what} is not a JSON object.`);
  }
  const cloudflare = parsed['cloudflare'];
  const bindings = isFields(cloudflare) ? cloudflare['bindings'] : undefined;
  if (!isFields(bindings)) {
    throw new Stopped(`${what} has no cloudflare.bindings.`);
  }
  for (const name of ['ROOT_SECRET', 'SETUP_CODE']) {
    const binding = bindings[name];
    const description = isFields(binding) ? binding['description'] : undefined;
    if (typeof description !== 'string') {
      continue;
    }
    const found = /\]\((https:\/\/[^)\s]+)\)/u.exec(description);
    if (found !== null) {
      const address = found[1];
      if (address !== undefined) {
        return address;
      }
    }
  }
  throw new Stopped(
    `${what} does not hold a link to the keys page. Restore it from the repository.`,
  );
}
