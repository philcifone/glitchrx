# glitchRx site

The docs and showcase site, built with [Astro](https://astro.build). It is
plain static files once built: no server code, no tracking, nothing loaded
from elsewhere.

## Working on it

```sh
npm install        # once (or `just site` from the repo root)
npm run dev        # http://0.0.0.0:4340, rebuilds as you edit
npm run build      # the finished site in dist/
npm run preview    # serve dist/ on port 4340, to check a build
npm run check      # type check (part of the repo's `just check`)
```

The dev server encodes pictures on demand and can be slow on the gallery;
`build` then `preview` shows the real thing.

## Adding to the gallery

Each photo is a folder in `src/content/gallery/`:

```
src/content/gallery/athens-night/
  index.md     its title, alt text and place in the order
  1.glrx       the first version
  2.glrx       more versions, shown in the filmstrip in name order
```

`index.md`:

```
---
title: "Lights over Athens(ville)"
alt: "What the picture shows, for people who cannot see it"
order: 3
---
```

- **Folder names** are only an ID: lowercase letters, numbers and dashes
  (`athens-night`). Renaming a picture never needs a new folder.
- **Titles** can hold any characters inside the double quotes; a double
  quote in a title needs a backslash: `"The \"Real\" One"`.
- **Order** runs low to high, top to bottom (default 100). `draft: true`
  hides a photo without removing it.
- **Versions** are `.glrx` projects saved from glitchRx. At build time each
  is rendered at full quality with `../target/release/glitchrx` (or the
  program in `$GLITCHRX`), and its setlist is read for the card under the
  picture. The original inside the first project is what press and hold
  shows (or an `original.jpg` you put in the folder). If the program is
  missing, the project's small preview is used.
- **An exported picture** with the same name as a project (`1.jpg` beside
  `1.glrx`) is used instead of rendering it: handy when the project was
  saved at a smaller work size than the export.
- **To leave a project out** without deleting it, rename it to end in
  `.skip`.

Renders are cached in `.cache/`, so only new or changed projects take time
(a full build from nothing is a few minutes; after that, seconds).

`.glrx` files are not in git (they are 9 to 33 MB each). They live only on
the machine that builds the site, so keep that folder in its backups.

## Docs pages

The guide pages are Markdown in `src/content/guide/`. Effects and what's new
come straight from the repo (`docs/effects.md`, `CHANGELOG.md`); the list of
pages is `DOCS` in `src/content.config.ts`.

## Publishing

Build here, then copy `dist/` to whatever serves it:

```sh
npm run build
rsync -a --delete dist/ USER@HOST:/srv/glitchrx-site/
```

Any static web server works (nginx, Caddy), on a VPS or behind a Cloudflare
Tunnel.

## App screenshots

The screenshots on the front page live in `../docs/images/`, shared with the
repo's README. To retake them after the app's look changes: run a throwaway
`glitchrx serve` with `--root` on a folder of gallery projects (and its own
`--config` and `--setlists`, so yours are untouched), open each project in
a dark-mode browser at 1440 x 900 (computer, 2x) and 390 x 664 (phone, 3x),
fold the jams, and save them as WebP: 2000 px wide for the computer, 780 px
for the phones. Keep the same file names and both pages pick them up.
