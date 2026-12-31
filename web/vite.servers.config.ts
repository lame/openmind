import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

/**
 * The script for websites' own servers. It shares code with the one for pages, and each has to be
 * one file, so it is built by itself, into the same folder.
 */
export default defineConfig({
  publicDir: false,
  build: {
    target: 'es2022',
    sourcemap: true,
    emptyOutDir: false,
    lib: {
      entry: fileURLToPath(new URL('src/elements/flags-server-v1.ts', import.meta.url)),
      formats: ['es'],
      fileName: () => 'embed/flags-server-v1.js',
    },
  },
});
