import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['tools/**/*.test.ts'], exclude: ['tools/hooks/**'] } },
      // Longer than a screen is waited for: web/src/testing/screen.tsx.
      { test: { name: 'web', include: ['web/src/**/*.test.{ts,tsx}'], testTimeout: 30_000 } },
      // Inside Cloudflare's runtime, on this machine.
      {
        test: {
          name: 'worker',
          include: ['tests/worker/**/*.test.ts'],
          globalSetup: 'tests/worker/build.ts',
          testTimeout: 30_000,
        },
      },
      // Makes real commits in a copy of the repository, so it takes minutes. CI runs it. A good
      // commit runs every test, which took CI up to five minutes on 2026-12-26.
      { test: { name: 'hooks', include: ['tools/hooks/**/*.test.ts'], testTimeout: 600_000 } },
    ],
  },
});
