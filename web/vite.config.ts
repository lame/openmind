import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [react()],
  build: { target: 'es2022', sourcemap: true },
  // `npx wrangler dev` in crates/api answers here.
  // It keeps the address of this page, or the server would take a change for one from another site.
  server: { proxy: { '/api': { target: 'http://localhost:8787', changeOrigin: false, ws: true } } },
});
