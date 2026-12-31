import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { developers } from './developers.ts';
import { liveKit } from './live-kit.ts';
import { oneLanguage } from './one-language.ts';

/** Websites keep the address of these, so they have no mark of their content in their names. */
const LASTING: Readonly<Record<string, string>> = {
  elements: 'embed/v1.js',
  flags: 'embed/flags-v1.js',
  sdk: 'sdk/v1.js',
};

export default defineConfig({
  plugins: [oneLanguage(), react(), developers(), liveKit()],
  build: {
    target: 'es2022',
    sourcemap: true,
    rolldownOptions: {
      input: {
        app: fileURLToPath(new URL('index.html', import.meta.url)),
        box: fileURLToPath(new URL('pay-box.html', import.meta.url)),
        live: fileURLToPath(new URL('live.html', import.meta.url)),
        elements: fileURLToPath(new URL('src/elements/v1.ts', import.meta.url)),
        flags: fileURLToPath(new URL('src/elements/flags-v1.ts', import.meta.url)),
        sdk: fileURLToPath(new URL('../packages/sdk/src/index.ts', import.meta.url)),
      },
      // Or what the kit and the script for flags give to websites would be taken for unused.
      preserveEntrySignatures: 'exports-only',
      output: {
        entryFileNames: ({ name }) => LASTING[name] ?? 'assets/[name]-[hash].js',
      },
    },
  },
  // `npx wrangler dev` in crates/api answers here.
  // It keeps the address of this page, or the server would take a change for one from another site.
  server: { proxy: { '/api': { target: 'http://localhost:8787', changeOrigin: false, ws: true } } },
});
