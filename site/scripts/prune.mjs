// Runs after `astro build` (npm's postbuild hook): deletes the pictures in
// dist/_astro that no page, stylesheet or script refers to.
//
// Astro copies every imported picture into the build as well as the sizes
// it makes from it, and the gallery imports its prepared pictures, which are
// lossless PNGs of up to 11 MB each (scripts/gallery.mjs). The pages only use
// the AVIF copies, so the PNGs would be published for nothing.
import { readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';

const DIST = new URL('../dist/', import.meta.url).pathname;
const PICTURE = /\.(png|jpe?g|tiff?|webp|avif)$/i;

/** Every file under a folder, as paths. */
const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));

const files = walk(DIST);
const text = files.filter((f) => /\.(html|css|js|json|xml|webmanifest)$/.test(f)).map((f) => readFileSync(f, 'utf8')).join('\n');
let freed = 0;
for (const f of files) {
  const name = f.split('/').pop();
  if (!f.includes('/_astro/') || !PICTURE.test(name) || text.includes(name)) continue;
  freed += statSync(f).size;
  rmSync(f);
}
console.log(`prune: removed ${(freed / 2 ** 20).toFixed(0)} MB of unused pictures`);
