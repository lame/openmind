import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const FOR_SITES = new Map([
  ['elements', 'embed/v1.js'],
  ['flags', 'embed/flags-v1.js'],
]);

export default defineConfig({
  plugins: [react()],
  build: {
    target: 'es2022',
    sourcemap: true,
    rolldownOptions: {
      // Websites import from the script for flags.
      preserveEntrySignatures: 'allow-extension',
      input: {
        app: fileURLToPath(new URL('index.html', import.meta.url)),
        box: fileURLToPath(new URL('pay-box.html', import.meta.url)),
        elements: fileURLToPath(new URL('src/elements/v1.ts', import.meta.url)),
        flags: fileURLToPath(new URL('src/elements/flags-v1.ts', import.meta.url)),
      },
      output: {
        // Websites keep the address of these, so they have no mark of their content in their names.
        entryFileNames: ({ name }) => FOR_SITES.get(name) ?? 'assets/[name]-[hash].js',
      },
    },
  },
  // `npx wrangler dev` in crates/api answers here.
  // It keeps the address of this page, or the server would take a change for one from another site.
  server: { proxy: { '/api': { target: 'http://localhost:8787', changeOrigin: false, ws: true } } },
});
