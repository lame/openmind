import { dirname, resolve } from 'node:path';
import { createTestHarness, experimental_readRawConfig, type TestHarness } from 'wrangler';

/** For tests only: 32 zero bytes, and a code from the API description. */
export const ROOT_SECRET = 'A'.repeat(43);
export const SETUP_CODE = 'example-set-up-code';

/** A Worker that `build.ts` has compiled, so its own build command is left out. */
export function built(config: string, more: Record<string, string> = {}) {
  const { rawConfig } = experimental_readRawConfig({ config });
  rawConfig.main = resolve(dirname(config), rawConfig.main ?? '');
  if (rawConfig.assets?.directory !== undefined) {
    rawConfig.assets.directory = resolve(dirname(config), rawConfig.assets.directory);
  }
  rawConfig.vars = {
    ROOT_SECRET,
    SETUP_CODE,
    EMAIL_FROM: 'studio@example.com',
    NEAR: 'enam',
    ...more,
  };
  delete rawConfig.build;
  delete rawConfig.env;
  return rawConfig;
}

export const serve = (config: string, vars?: Readonly<Record<string, string>>): TestHarness =>
  createTestHarness({ workers: [{ config: built(config, vars) }] });

/**
 * The same over https, for real browsers: Safari's engine keeps no secure cookie from a page without it.
 * The certificate is made up, so they have to be told to take it.
 */
export function serveForBrowsers(config: string, vars: Readonly<Record<string, string>>) {
  const settings = built(config, vars);
  settings.dev = { ...settings.dev, local_protocol: 'https' };
  return createTestHarness({ workers: [{ config: settings }] });
}
