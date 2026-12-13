// Smush (0.10.0): what a saved project carries of a smush. The open page
// always keeps the smushed jams (so Unsmush works until it closes); a
// project saved with Keep the smushed jams off leaves them out, with the
// pictures and sounds only they used. Pure, so it is tested on its own
// (smush.test.ts); app.svelte.ts uses it.
import type { RecipeState, StepDto } from './types';

/**
 * The pictures and sounds only the smushed jams use: named by a kept jam
 * and by no jam below them. `assetIds` gives the ones a jam names.
 */
export function onlyKept(kept: StepDto[], below: StepDto[], assetIds: (s: StepDto) => string[]): string[] {
  const live = new Set(below.flatMap(assetIds));
  return [...new Set(kept.flatMap(assetIds))].filter((id) => !live.has(id));
}

/** Whether a project saved now carries the smushed jams. */
export function savesJams(r: RecipeState): boolean {
  return r.smush?.keep !== false;
}

/**
 * The setlist a project saves when it does not carry the smushed jams:
 * the smush with no jams (one-way, once reopened), and the pictures and
 * sounds in `gone` taken off the setlist's lists. Everything else as is.
 */
export function withoutKeptJams(r: RecipeState, gone: Iterable<string>): RecipeState {
  const out = new Set(gone);
  const without = (m?: Record<string, string>) => {
    const left = Object.fromEntries(Object.entries(m ?? {}).filter(([id]) => !out.has(id)));
    return Object.keys(left).length ? left : undefined;
  };
  return {
    ...r,
    smush: r.smush && { ...r.smush, jams: [] },
    pictures: without(r.pictures),
    sounds: without(r.sounds),
  };
}
