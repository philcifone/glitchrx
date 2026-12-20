// Vite config for the glitchrx web GUI.
//
// `npm run build` writes dist/, which build.rs in crates/glitchrx-serve
// embeds into the binary. `npm run dev` serves the UI with hot reload and
// proxies /api to the development server (`just serve`, port 7878).
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

const api = process.env.GLITCHRX_API ?? 'http://127.0.0.1:7878';

export default defineConfig(({ command }) => {
  // One id per build of the page, compiled into it and written beside it
  // (dist/build-id.txt), which build.rs embeds in the server. A page left
  // open across a server update compares the two before saving and asks
  // for a reload (app.svelte.ts, `current`). The dev server is 'dev' and
  // never compared.
  const build = command === 'build' ? `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}` : 'dev';
  return {
    define: { __GLITCHRX_BUILD__: JSON.stringify(build) },
    plugins: [
      svelte(),
      {
        name: 'glitchrx-build-id',
        apply: 'build',
        writeBundle(opts) {
          writeFileSync(join(opts.dir ?? 'dist', 'build-id.txt'), build);
        },
      },
    ],
    // rx-ui, the family's shared web package, ships TypeScript source:
    // compiled with the app's own code, not pre-bundled as a dependency.
    optimizeDeps: { exclude: ['rx-ui'] },
    build: {
      target: 'es2022',
      // The browsers to build CSS for. The minifier adds the vendor prefixes
      // these need (Safari's -webkit-backdrop-filter) by itself, so the
      // source writes only the standard property. Writing both by hand does
      // not work: the minifier merges them and keeps one, which left every
      // blur in the app working in Safari only (found 2026-11-30, as on the
      // site).
      cssTarget: ['chrome111', 'firefox113', 'safari16.2', 'ios16.2'],
      // Fonts are small; keep them as files rather than inlined data URIs.
      assetsInlineLimit: 0,
    },
    server: {
      // Reachable over the LAN/VPN during development.
      host: '0.0.0.0',
      port: 5173,
      proxy: { '/api': api },
    },
  };
});
