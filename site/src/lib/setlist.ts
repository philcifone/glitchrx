// Reads a gallery picture's setlist (`NAME.setlist.toml`, as glitchRx writes
// it) and turns each jam into one short line for the page:
//
//   pixelsort  mode=luma, dir=down
//   pull       3 strokes
//
// Only what the setlist says is shown: parameters left at their defaults are
// not written out by glitchRx, so a jam with none shows just its effect.
import { readFileSync, existsSync } from 'node:fs';
import { parse } from 'smol-toml';

export interface JamLine {
  /** The effect, or the jam's own name when it was given one. */
  name: string;
  /** Its settings, as `key=value` pairs, or a count of strokes for a pull. */
  detail: string;
  /** The jam has a mask (shows only in part of the picture). */
  masked: boolean;
}

/** Keys of a jam that are bookkeeping, not settings worth showing. */
const HIDDEN = new Set(['effect', 'effect_version', 'seed', 'name', 'mask', 'pull', 'enabled']);

/** Reads `path` if it exists; undefined when the picture has no setlist. */
export function readSetlist(path: string): JamLine[] | undefined {
  if (!existsSync(path)) return undefined;
  // Seeds are 64-bit and overflow a JavaScript number: read those (only) as
  // BigInts. They are never shown.
  const doc = parse(readFileSync(path, 'utf8'), { integersAsBigInt: 'asNeeded' }) as { jam?: Record<string, unknown>[]; step?: Record<string, unknown>[] };
  // Setlists from before 0.4.0 call their jams `step`.
  const jams = doc.jam ?? doc.step ?? [];
  return jams
    .filter((j) => j.enabled !== false)
    .map((j) => {
      const effect = String(j.effect);
      const pull = Array.isArray(j.pull) ? j.pull.length : 0;
      const detail =
        effect === 'pull'
          ? `${pull} ${pull === 1 ? 'mark' : 'marks'}`
          : Object.entries(j)
              .filter(([k, v]) => !HIDDEN.has(k) && typeof v !== 'object')
              .map(([k, v]) => `${k}=${v}`)
              .join(', ');
      return { name: typeof j.name === 'string' ? j.name : effect, detail, masked: j.mask != null };
    });
}
