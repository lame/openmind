import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'unit',
          include: [
            'deploy/**/*.test.ts',
            'tests/load/**/*.test.ts',
            'tools/**/*.test.ts',
            'packages/cli/**/*.test.ts',
          ],
          exclude: ['tools/hooks/**'],
        },
      },
      // Longer than a screen is waited for: web/src/testing/screen.tsx.
      {
        // The example of the kit for websites loads it as a website does.
        resolve: {
          alias: {
            'https://book.example.com/sdk/v1.js': `${import.meta.dirname}/packages/sdk/src/index.ts`,
          },
        },
        test: {
          name: 'web',
          include: ['web/src/**/*.test.{ts,tsx}', 'packages/sdk/src/**/*.test.ts'],
          setupFiles: [
            'web/src/testing/texts.ts',
            'web/src/testing/names.ts',
            'web/src/testing/popover.ts',
          ],
          testTimeout: 30_000,
        },
      },
      // Inside Cloudflare's runtime, on this machine.
      {
        test: {
          name: 'worker',
          include: ['tests/worker/**/*.test.ts'],
          globalSetup: 'tests/worker/build.ts',
          testTimeout: 30_000,
          // Each file starts a runtime of its own before its first test, and all start at once.
          hookTimeout: 60_000,
        },
      },
      // Makes real commits in a copy of the repository, so it takes minutes. CI runs it, and some of
      // its machines take twice as long as others.
      // A good commit runs every hook and compiles everything, on two processors in CI.
      { test: { name: 'hooks', include: ['tools/hooks/**/*.test.ts'], testTimeout: 2_400_000 } },
    ],
  },
});
