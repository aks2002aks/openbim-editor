import { defineConfig } from 'vite';

export default defineConfig({
  // On GitHub Pages the editor is served from a sub-path, given in BASE_PATH.
  base: process.env.BASE_PATH ?? '/',
  worker: { format: 'es' },
  // Working on the editor with the organisation server running: BIM_SERVER=http://127.0.0.1:5187 npm run dev
  server: process.env.BIM_SERVER ? { proxy: { '/api': process.env.BIM_SERVER, '/mcp': process.env.BIM_SERVER } } : {},
});
