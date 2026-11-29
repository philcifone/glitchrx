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
});
