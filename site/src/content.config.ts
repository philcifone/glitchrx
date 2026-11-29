// Content collections: the folders the site reads at build time.
//
// The gallery: one folder per photo in src/content/gallery, its index.md
// giving the title, alt text and order, beside the photo's versions
// (.glrx projects or pictures). scripts/gallery.mjs turns the versions into
// pictures and setlists under src/generated/gallery before Astro runs; see
// it for the folder's layout. Astro then serves them as WebP at the sizes a
// screen needs.
import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';

const gallery = defineCollection({
  loader: glob({
    pattern: '*/index.md',
    base: './src/content/gallery',
    // Name each photo by its folder.
    generateId: ({ entry }) => entry.split('/')[0],
  }),
  schema: () =>
    z.object({
      title: z.string(),
      /** What the pictures show, for screen readers. */
      alt: z.string(),
      /** Place in the gallery, smallest first. */
      order: z.number().default(100),
      /** Hidden from the site while true. */
      draft: z.boolean().default(false),
    }),
});

/**
 * The docs: Markdown files in the repo, so a change to the app and to its
 * docs land in the same commit. Each maps a file (from the repo's root) to
 * the page it becomes (/docs/NAME/); its first heading is the page's title.
 *
 * Most are written for the site, in site/src/content/guide. Effects and
 * What's new come straight from the repo's own docs/effects.md (generated
 * from the code) and CHANGELOG.md. The repo's hosting.md and VOCAB.md are
 * for development; the site has its own versions for readers.
 */
export const DOCS: Record<string, { file: string; title: string }> = {
  install: { file: 'site/src/content/guide/install.md', title: 'Install' },
  'first-jam': { file: 'site/src/content/guide/first-jam.md', title: 'Your first jam' },
  setlists: { file: 'site/src/content/guide/setlists.md', title: 'Setlists' },
  hosting: { file: 'site/src/content/guide/hosting.md', title: 'Hosting' },
  effects: { file: 'docs/effects.md', title: 'Effects' },
  glossary: { file: 'site/src/content/guide/glossary.md', title: 'Glossary' },
  glrx: { file: 'site/src/content/guide/glrx.md', title: 'The .glrx format' },
  'whats-new': { file: 'CHANGELOG.md', title: "What's new" },
  faq: { file: 'site/src/content/guide/faq.md', title: 'FAQ' },
};

const docs = defineCollection({
  loader: glob({
    base: '..',
    pattern: Object.values(DOCS).map((d) => d.file),
    // Name each entry by its page, not its file.
    generateId: ({ entry }) => Object.keys(DOCS).find((k) => DOCS[k].file === entry) ?? entry,
  }),
});

export const collections = { gallery, docs };
