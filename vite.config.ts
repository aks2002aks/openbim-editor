import { defineConfig } from 'vite';

export default defineConfig({
  // On GitHub Pages the editor is served from a sub-path, given in BASE_PATH.
  base: process.env.BASE_PATH ?? '/',
  worker: { format: 'es' },
});
