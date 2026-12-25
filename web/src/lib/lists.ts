// A setlist's named masks and pieces (0.12.0): tables that jams and mask
// parts point into by number, from 1, as they do into its groups. There are
// no controls for them here yet; a setlist that has them (made in photoRx,
// or by hand) opens, renders and saves whole.

import type { Lists, Mask, MaskOp, StepDto } from './types';

/** A setlist's lists, without the empty ones. */
export function listsOf(r: Lists): Lists {
  return {
    ...(r.masks?.length ? { masks: r.masks } : {}),
    ...(r.pieces?.length ? { pieces: r.pieces } : {}),
  };
}

/** Mask parts with the numbers they name moved up. */
const moveOps = (ops: MaskOp[], masks: number, pieces: number): MaskOp[] =>
  ops.map((o) => {
    if (o.shape === 'mask') return { ...o, mask: o.mask + masks };
    if (o.shape === 'piece') return { ...o, piece: o.piece + pieces };
    return o;
  });

/**
 * Add one setlist's lists after another's, for its jams to join the
 * other's: the lists together, and what to do to each jam that comes.
 */
export function joinLists(into: Lists, from: Lists): { lists: Lists; moved: <T extends StepDto>(s: T) => T } {
  const masks = into.masks?.length ?? 0;
  const pieces = into.pieces?.length ?? 0;
  const lists: Lists = {
    masks: [
      ...(into.masks ?? []),
      ...(from.masks ?? []).map((m) => (m.op ? { ...m, op: moveOps(m.op, masks, pieces) } : m)),
    ],
    pieces: [...(into.pieces ?? []), ...(from.pieces ?? []).map((p) => ({ ...p, mask: p.mask + masks }))],
  };
  const mask = (m: Mask): Mask => (m.op ? { ...m, op: moveOps(m.op, masks, pieces) } : m);
  return {
    lists: listsOf(lists),
    moved: (s) => ({
      ...s,
      ...(s.mask ? { mask: mask(s.mask) } : {}),
      ...(s.pieces ? { pieces: s.pieces.map((p) => p + pieces) } : {}),
      ...(s.order ? { order: s.order.map(([p, c]): [number, number] => [p + pieces, c]) } : {}),
    }),
  };
}
