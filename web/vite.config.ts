// Vite config for the glitchrx web GUI.
//
// `npm run build` writes dist/, which build.rs in crates/glitchrx-serve
// embeds into the binary. `npm run dev` serves the UI with hot reload and
// proxies /api to a running `glitchrx serve` (default port 7878).
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

const api = process.env.GLITCHRX_API ?? 'http://127.0.0.1:7878';

export default defineConfig({
  plugins: [svelte()],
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
});
