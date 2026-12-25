// A preset's jams may name masks and pieces of the setlist's lists (rx-ui's
// lists.ts) by number, and the numbers move as the lists change. A preset
// group keeps the lists its jams came with; here its jams are compared, and
// saved, by what they name rather than by number.

import { dropUnused, listsOf, type Lists } from 'rx-ui/lists';
import type { MaskOp } from 'rx-ui/mask';
import type { StepDto } from './types';

/** The masks and pieces `steps` use, straight or through one another. */
function named(l: Lists, steps: StepDto[]): { masks: Set<number>; pieces: Set<number> } {
  const masks = new Set<number>();
  const pieces = new Set<number>();
  const ops = (list: MaskOp[] | undefined) => {
    for (const o of list ?? []) {
      if (o.shape === 'mask') mask(o.mask);
      if (o.shape === 'piece') piece(o.piece);
    }
  };
  const mask = (n: number) => {
    if (masks.has(n)) return;
    masks.add(n);
    ops(l.masks?.[n - 1]?.op);
  };
  const piece = (n: number) => {
    if (pieces.has(n)) return;
    pieces.add(n);
    const p = l.pieces?.[n - 1];
    if (p) mask(p.mask);
  };
  for (const s of steps) {
    ops(s.mask?.op);
    s.pieces?.forEach(piece);
  }
  return { masks, pieces };
}

/** `steps` with only the lists they use, numbered for them. */
export function onlyUsed(l: Lists, steps: StepDto[]): { lists: Lists; steps: StepDto[] } {
  const used = named(l, steps);
  // Emptied, a mask nothing names is taken out with the unused pieces.
  const masks = l.masks?.map((m, i) => (used.masks.has(i + 1) ? m : { ...m, op: [] }));
  const { lists, users } = dropUnused({ ...l, masks }, steps);
  return { lists: listsOf(lists), steps: users };
}
