import { dirname, resolve } from 'node:path';
import { createTestHarness, experimental_readRawConfig, type TestHarness } from 'wrangler';

/** Runs a Worker that `build.ts` has compiled, so its own build command is left out. */
export function serve(config: string): TestHarness {
  const { rawConfig } = experimental_readRawConfig({ config });
  rawConfig.main = resolve(dirname(config), rawConfig.main ?? '');
  if (rawConfig.assets?.directory !== undefined) {
    rawConfig.assets.directory = resolve(dirname(config), rawConfig.assets.directory);
  }
  delete rawConfig.build;
  delete rawConfig.env;
  return createTestHarness({ workers: [{ config: rawConfig }] });
}
