// Content collections: the folders the site reads at build time.
//
// The gallery: one Markdown file per picture in src/content/gallery, next to
// the picture itself and, if it has one, its setlist:
//
//   blue-hour.jpg
//   blue-hour.md             title, alt text, order (the front matter)
//   blue-hour.setlist.toml   optional: the jams, shown beside the picture
//
// The picture goes through Astro's image pipeline (resized, served as WebP
// at the sizes a screen needs), so a full-size export can be dropped in.
import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';

const gallery = defineCollection({
  loader: glob({ pattern: '*.md', base: './src/content/gallery' }),
  schema: ({ image }) =>
    z.object({
      title: z.string(),
      picture: image(),
      /** What the picture shows, for screen readers. */
      alt: z.string(),
      /** Place in the gallery, smallest first. */
      order: z.number().default(100),
      /** Hidden from the site while true. */
      draft: z.boolean().default(false),
    }),
});

/**
 * The docs: Markdown files that live in the repo beside the code, so a change
 * to the app and to its docs land in the same commit. Each maps a file to the
 * page it becomes (/docs/NAME/). Their first heading is the page's title.
 */
export const DOCS: Record<string, { file: string; title: string }> = {
  hosting: { file: 'docs/hosting.md', title: 'Hosting' },
  effects: { file: 'docs/effects.md', title: 'Effects' },
  glossary: { file: 'VOCAB.md', title: 'Glossary' },
  'whats-new': { file: 'CHANGELOG.md', title: "What's new" },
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
