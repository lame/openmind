import type { Backdrop, Kit, Layout, Meeting } from './kit.ts';

/** Browsers keep these files for a year, so their address has the version. `live-kit.ts` checks it. */
export const VERSIONS = { core: '2.2.0', screens: '2.2.0', backdrop: '0.0.3' };
const PLACE = '/live-kit/';
export const FILES = {
  core: `${PLACE}core-${VERSIONS.core}.js`,
  screens: `${PLACE}screens-${VERSIONS.screens}/`,
  backdrop: `${PLACE}backdrop-${VERSIONS.backdrop}.js`,
};

interface Core {
  init(ask: Parameters<Kit['open']>[0]): Promise<Meeting>;
}
interface Screens {
  createDefaultConfig(): Layout;
  useLanguage(own: Readonly<Record<string, string>>): (name: string) => string;
}

const hasAll = (value: unknown, names: readonly string[]): boolean =>
  (typeof value === 'object' || typeof value === 'function') &&
  value !== null &&
  names.every((name) => typeof Reflect.get(value, name) === 'function');
const isCore = (value: unknown): value is Core => hasAll(value, ['init']);
const isScreens = (value: unknown): value is Screens =>
  hasAll(value, ['createDefaultConfig', 'useLanguage']);
const isBackdrop = (value: unknown): value is Backdrop => hasAll(value, ['isSupported', 'init']);

function script(address: string, type: 'module' | ''): Promise<void> {
  return new Promise((resolve, reject) => {
    const tag = document.createElement('script');
    tag.type = type;
    tag.src = address;
    tag.onload = () => {
      resolve();
    };
    tag.onerror = () => {
      tag.remove();
      reject(new Error(`${address} did not load`));
    };
    document.head.append(tag);
  });
}

const module = async (address: string): Promise<unknown> => {
  const found: unknown = await import(/* @vite-ignore */ address);
  return found;
};

/** Loads what the room is made of. It is large, so only for whoever may go in. */
export async function loadKit(): Promise<Kit> {
  const [, screens] = await Promise.all([
    script(FILES.core, ''),
    module(`${FILES.screens}index.esm.js`),
    script(`${FILES.screens}realtimekit-ui.esm.js`, 'module'),
  ]);
  const core: unknown = Reflect.get(window, 'RealtimeKitClient');
  if (!isCore(core) || !isScreens(screens)) {
    throw new Error('The meeting kit is not what it was');
  }
  return {
    open: (ask) => core.init(ask),
    layout: () => screens.createDefaultConfig(),
    words: (own) => screens.useLanguage(own),
  };
}

export async function loadBackdrop(): Promise<Backdrop> {
  const file = await module(FILES.backdrop);
  const found: unknown =
    typeof file === 'object' && file !== null ? Reflect.get(file, 'default') : undefined;
  if (!isBackdrop(found)) {
    throw new Error('What changes the background is not what it was');
  }
  return found;
}
