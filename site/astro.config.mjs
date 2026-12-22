// The glitchRx docs and showcase site (roadmap: "the docs and showcase
// site"). Static: `npm run build` writes plain files to dist/, which any web
// server can host. It lives in the app's repo so the docs change in the same
// commit as the code.
import { defineConfig } from 'astro/config';

export default defineConfig({
  // Dev server on the LAN, like the app's (see CLAUDE.md). Its own port, as
  // Astro's usual 4321 is often taken by another project's site.
  server: { host: '0.0.0.0', port: 4340 },
  // No telemetry, no prefetching from other hosts: a quiet static site.
  devToolbar: { enabled: false },
  // Code blocks: colors for both looks (the docs page picks by the
  // system's). One theme alone, a dark one, was pale text on cream.
  markdown: { shikiConfig: { themes: { light: 'github-light', dark: 'github-dark' } } },
  // Astro's cache, above all the gallery's encoded images, kept out of
  // node_modules (its usual home): `npm ci`, which `just site` runs, wipes
  // node_modules, and every deploy then re-encoded all ~140 images from the
  // full-size originals, minutes instead of seconds. Gitignored (.cache/);
  // delete it to force a full re-encode.
  cacheDir: './.cache/astro',
  vite: {
    // The app screenshots live in ../docs/images, shared with the README;
    // the dev server may read files there.
    server: { fs: { allow: ['..'] } },
    build: {
      // The browsers to build CSS for. The minifier adds vendor prefixes
      // these need (Safari's -webkit-backdrop-filter) by itself, so the
      // source writes only the standard property. Writing both by hand
      // does not work: the minifier merges them and keeps one, which left
      // the bar without its effect everywhere but Safari.
      cssTarget: ['chrome111', 'firefox113', 'safari16.2', 'ios16.2'],
    },
  },
});
