import { defineConfig } from 'vite';

// One file that needs nothing but Node.
export default defineConfig({
  build: {
    ssr: 'src/main.ts',
    target: 'node22',
    outDir: 'dist',
    emptyOutDir: true,
    minify: false,
    rolldownOptions: { output: { entryFileNames: 'openmind.js', banner: '#!/usr/bin/env node' } },
  },
});
