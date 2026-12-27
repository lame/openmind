import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { oneLanguage } from './one-language.ts';

export default defineConfig({
  plugins: [oneLanguage(), react()],
  build: {
    target: 'es2022',
    sourcemap: true,
    rolldownOptions: {
      input: {
        app: fileURLToPath(new URL('index.html', import.meta.url)),
        box: fileURLToPath(new URL('pay-box.html', import.meta.url)),
        elements: fileURLToPath(new URL('src/elements/v1.ts', import.meta.url)),
      },
      output: {
        // Websites keep the address of this one, so it has no mark of its content in its name.
        entryFileNames: ({ name }) =>
          name === 'elements' ? 'embed/v1.js' : 'assets/[name]-[hash].js',
      },
    },
  },
  // `npx wrangler dev` in crates/api answers here.
  // It keeps the address of this page, or the server would take a change for one from another site.
  server: { proxy: { '/api': { target: 'http://localhost:8787', changeOrigin: false, ws: true } } },
});
