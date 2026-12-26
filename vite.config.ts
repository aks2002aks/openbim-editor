import { defineConfig } from 'vite';

export default defineConfig({
  // On GitHub Pages the editor is served from a sub-path, given in BASE_PATH.
  base: process.env.BASE_PATH ?? '/',
  worker: { format: 'es' },
  // The page of "npm run dev" uses the organisation server of "npm run server", so both show the same projects.
  // The Host header stays as it is: the server compares it with the page's address to keep other sites out.
  server: { proxy: Object.fromEntries(['/api', '/mcp'].map((path) => [path, { target: process.env.BIM_SERVER ?? 'http://127.0.0.1:5187', changeOrigin: false }])) },
});
