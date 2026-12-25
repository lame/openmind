import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['tools/**/*.test.ts'], exclude: ['tools/hooks/**'] } },
      // Makes real commits in a copy of the repository, so it takes minutes. CI runs it.
      { test: { name: 'hooks', include: ['tools/hooks/**/*.test.ts'], testTimeout: 300_000 } },
    ],
  },
});
