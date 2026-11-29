// Prepares the gallery's pictures before Astro runs (npm's predev and
// prebuild hooks call it).
//
// Each photo is a folder in src/content/gallery:
//
//   boardwalk/
//     index.md           title, alt text, order (typed once, per photo)
//     1.glrx             a version: a glitchRx project
//     1.jpg              optional: an export of 1.glrx, used in place of
//                        rendering it (for a version touched up afterwards)
//     2.jpg              a version with no project: a picture alone, with
//     2.setlist.toml     its setlist if there is one
//     original.jpg       optional: the photo before any jams, when no
//                        project carries it
//
// For each version it writes, under src/generated/gallery/PHOTO/:
//
//   NAME.png             the picture: the export beside the project, or the
//                        project rendered by the glitchrx binary at full size
//   NAME.setlist.toml    its setlist
//   original.png         the photo before, from the first project (or
//                        original.* in the folder)
//
// Every picture is re-saved on the way (at most 2400 px on the longer side),
// so nothing but pixels reaches the site: camera, date and any other file
// information are dropped. It is saved as a lossless PNG: Astro compresses it
// once, as AVIF, for the page. (Compressing twice, and JPEG's half-resolution
// color in particular, smeared the pixel-sized color of glitch art.) Renders are cached in .cache/ by the
// project's contents, so an unchanged project is rendered once.

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { unzipSync } from 'fflate';
import sharp from 'sharp';

const SITE = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = join(SITE, 'src/content/gallery');
const OUT = join(SITE, 'src/generated/gallery');
const CACHE = join(SITE, '.cache/renders');
/** The glitchrx binary: $GLITCHRX, or the repo's release build. */
const BIN = process.env.GLITCHRX ?? join(SITE, '../target/release/glitchrx');
/** The longest side a picture keeps; the site's largest view is 2400 px. */
const SIDE = 2400;
const PICTURE = new Set(['.jpg', '.jpeg', '.png', '.webp', '.tif', '.tiff', '.avif']);

/** Re-saves a picture as a PNG, metadata dropped (sharp's default). */
async function writePicture(input, path) {
  await sharp(input, { limitInputPixels: 200_000_000 })
    .rotate() // apply the orientation tag before it is dropped
    .resize({ width: SIDE, height: SIDE, fit: 'inside', withoutEnlargement: true })
    .png({ compressionLevel: 3 })
    .toFile(path);
}

/** A project's entries, by name (only the ones we use). */
function openProject(path) {
  const files = unzipSync(readFileSync(path), {
    filter: (f) => ['setlist.toml', 'recipe.toml', 'preview.jpg'].includes(f.name) || f.name.startsWith('original.'),
  });
  const original = Object.keys(files).find((n) => n.startsWith('original.'));
  return {
    setlist: files['setlist.toml'] ?? files['recipe.toml'],
    original: original ? files[original] : undefined,
    preview: files['preview.jpg'],
  };
}

/** Renders a project at full size with glitchrx, cached by its contents. */
function render(path) {
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex').slice(0, 24);
  const cached = join(CACHE, `${hash}.png`);
  if (existsSync(cached)) return cached;
  if (!existsSync(BIN)) return undefined;
  mkdirSync(CACHE, { recursive: true });
  console.log(`gallery: rendering ${path.slice(SOURCE.length + 1)}`);
  execFileSync(BIN, [path, cached], { stdio: ['ignore', 'ignore', 'inherit'] });
  return cached;
}

rmSync(OUT, { recursive: true, force: true });
let count = 0;

for (const photo of readdirSync(SOURCE, { withFileTypes: true })) {
  if (!photo.isDirectory()) continue;
  const dir = join(SOURCE, photo.name);
  const out = join(OUT, photo.name);
  mkdirSync(out, { recursive: true });
  const names = readdirSync(dir).sort();
  const stems = (ext) => names.filter((n) => extname(n).toLowerCase() === ext).map((n) => basename(n, extname(n)));
  const pictureFor = (stem) => names.find((n) => basename(n, extname(n)) === stem && PICTURE.has(extname(n).toLowerCase()));
  let original = names.find((n) => basename(n, extname(n)) === 'original' && PICTURE.has(extname(n).toLowerCase()));
  if (original) await writePicture(join(dir, original), join(out, 'original.png'));

  // Versions with a project: its setlist, the export beside it or a render.
  const projects = stems('.glrx');
  for (const stem of projects) {
    const p = openProject(join(dir, `${stem}.glrx`));
    if (p.setlist) writeFileSync(join(out, `${stem}.setlist.toml`), p.setlist);
    if (!original && p.original) {
      await writePicture(Buffer.from(p.original), join(out, 'original.png'));
      original = 'from a project';
    }
    const exported = pictureFor(stem);
    const source = exported ? join(dir, exported) : render(join(dir, `${stem}.glrx`));
    if (source) {
      await writePicture(source, join(out, `${stem}.png`));
    } else if (p.preview) {
      console.warn(`gallery: ${photo.name}/${stem}.glrx: no glitchrx binary at ${BIN}; using its small preview`);
      await writePicture(Buffer.from(p.preview), join(out, `${stem}.png`));
    }
    count++;
  }

  // Versions without a project: a picture, and its setlist if any.
  for (const name of names) {
    const ext = extname(name).toLowerCase();
    const stem = basename(name, extname(name));
    if (!PICTURE.has(ext) || stem === 'original' || projects.includes(stem)) continue;
    await writePicture(join(dir, name), join(out, `${stem}.png`));
    const setlist = join(dir, `${stem}.setlist.toml`);
    if (existsSync(setlist)) writeFileSync(join(out, `${stem}.setlist.toml`), readFileSync(setlist));
    count++;
  }
}

console.log(`gallery: ${count} versions ready`);
