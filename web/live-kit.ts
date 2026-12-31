import { readdirSync, readFileSync } from 'node:fs';
import type { Plugin } from 'vite';
import { FILES, VERSIONS } from './src/live/kit-files.ts';

const PACKAGES = new URL('../node_modules/@cloudflare/', import.meta.url);

/** The folder of a package, once its version is the one in the address of its files. */
function packed(name: string, version: string): URL {
  const own = new URL(`${name}/`, PACKAGES);
  const facts: unknown = JSON.parse(readFileSync(new URL('package.json', own), 'utf8'));
  const found: unknown =
    typeof facts === 'object' && facts !== null ? Reflect.get(facts, 'version') : undefined;
  if (found !== version) {
    throw new Error(
      `${name} is ${String(found)} here. Write that in web/src/live/kit-files.ts too.`,
    );
  }
  return own;
}

/** Each file of the meeting kit, by its address on an instance. */
export function kitFiles(): ReadonlyMap<string, URL> {
  const core = packed('realtimekit', VERSIONS.core);
  const screens = new URL('dist/realtimekit-ui/', packed('realtimekit-ui', VERSIONS.screens));
  const backdrop = packed('realtimekit-virtual-background', VERSIONS.backdrop);
  return new Map([
    [FILES.core, new URL('dist/browser.js', core)],
    [FILES.backdrop, new URL('dist/index.es.js', backdrop)],
    ...readdirSync(screens)
      .filter((file) => file.endsWith('.js'))
      .map((file): [string, URL] => [`${FILES.screens}${file}`, new URL(file, screens)]),
  ]);
}

/**
 * Puts the meeting kit beside the app, as it came. Nothing of it is in our own files, and no other
 * server gives it to our visitors.
 */
export const liveKit = (): Plugin => ({
  name: 'live-kit',
  generateBundle() {
    for (const [address, file] of kitFiles()) {
      this.emitFile({ type: 'asset', fileName: address.slice(1), source: readFileSync(file) });
    }
  },
  configureServer({ middlewares }) {
    middlewares.use(({ url = '' }, response, next) => {
      const file = kitFiles().get(url);
      if (file === undefined) {
        next();
        return;
      }
      response.setHeader('Content-Type', 'text/javascript');
      response.end(readFileSync(file));
    });
  },
});
