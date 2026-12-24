import { defineConfig } from 'vite';

export default defineConfig({
  // rvt-web-viewer is linked from the folder next to this one.
  server: { fs: { allow: ['..'] } },
  worker: { format: 'es' },
});
