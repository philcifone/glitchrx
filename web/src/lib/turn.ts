// RX-UI: quarter turns, from photoRx, whose copy also turns tilts and spots.
// Quarter turns (0.11.0, from photoRx 0.17.0's lib/turn.ts): the
// setlist's `[frame] turns`, which way up the photo is.
//
// A turn says which way up the photo is, so the server turns the photo
// before anything else (glitchrx-core's `Recipe::frame`), and everything
// placed on it (the crop, masks, a pull's strokes and pins) lies on the
// photo the right way up. When the turn changes, these move with the
// photo, so each still covers what it did.
//
// Positions are shares of the picture's width and height. A clockwise turn
// takes the point (x, y) to (1 - y, x): the left edge comes to the top.
// Pixel distances are kept, so lengths stored as shares of the long side
// (brush sizes, a rectangle's size) stay as they are.
//
// The tilts turn too (tilts.ts). photoRx's also turns Retouch's spots, and
// records the turn a smushed picture was made at; here turns are locked while
// smushed (as the crop is). Pulls are glitchRx's own.

import { letters, type Text } from 'rx-ui/letters';
import { turnFill, type Figure } from 'rx-ui/paper';
import type { Crop, Lists, Mask, MaskOp, PullMark, StepState } from './types';

/** Clockwise (1) or counterclockwise (-1). */
export type TurnDir = 1 | -1;

/** Rounded to 6 places, as the crop is: a tidy recipe. */
const r6 = (v: number) => Math.round(v * 1e6) / 1e6;

/** Quarter turns after one more `dir`, 0 to 3. */
export const nextTurns = (turns: number, dir: TurnDir): number => (((turns + dir) % 4) + 4) % 4;

/** A `w` x `h` photo after `turns` quarter turns. */
export function turnedSize(w: number, h: number, turns: number): { w: number; h: number } {
  return turns % 2 === 1 ? { w: h, h: w } : { w, h };
}

/** A position after a quarter turn. */
export function turnPoint(x: number, y: number, dir: TurnDir): [number, number] {
  return dir === 1 ? [r6(1 - y), r6(x)] : [r6(y), r6(1 - x)];
}

/** A crop (or any rectangle in shares) after a quarter turn. */
export function turnRect(c: Crop, dir: TurnDir): Crop {
  return dir === 1
    ? { x: r6(1 - c.y - c.h), y: r6(c.x), w: r6(c.h), h: r6(c.w) }
    : { x: r6(c.y), y: r6(1 - c.x - c.w), w: r6(c.h), h: r6(c.w) };
}

/** A flat [x, y, x, y, ...] list after a quarter turn. */
function turnFlat(points: number[], dir: TurnDir): number[] {
  const out: number[] = [];
  for (let i = 0; i + 1 < points.length; i += 2) out.push(...turnPoint(points[i], points[i + 1], dir));
  return out;
}

const pair = (p: [number, number], dir: TurnDir) => turnPoint(p[0], p[1], dir);

type Size = { w: number; h: number };

/** Words stay upright: their box's middle goes where the turn takes it. `size`
 *  is the photo's before the turn. */
function turnText<T extends Text>(t: T, dir: TurnDir, { w, h }: Size): T {
  const long = Math.max(w, h);
  const half = [(t.width * long) / 2, ((letters.of(t)?.sketch.height ?? 1.2) * t.size * long) / 2];
  const [x, y] = turnPoint(t.at[0] + half[0] / w, t.at[1] + half[1] / h, dir);
  return { ...t, at: [r6(x - half[0] / h), r6(y - half[1] / w)] };
}

/** One mask component after a quarter turn. */
function turnOp(op: MaskOp, dir: TurnDir, size: Size): MaskOp {
  switch (op.shape) {
    case 'brush':
      return { ...op, stroke: op.stroke.map((s) => ({ ...s, points: turnFlat(s.points, dir) })) };
    case 'linear':
    case 'radial':
      return { ...op, from: pair(op.from, dir), to: pair(op.to, dir) };
    case 'rect':
    case 'ellipse':
      // Turned about its centre by a quarter: its sides trade places.
      return { ...op, center: pair(op.center, dir), size: [op.size[1], op.size[0]] };
    case 'path':
      // Corners [x, y] and smooth points [x, y, hx, hy]: the handle is a
      // position too.
      return { ...op, points: op.points.map((p) => turnFlat(p, dir)) };
    case 'color':
      return op.color ? { ...op, color: op.color.map((c) => ({ ...c, at: pair(c.at, dir) })) } : op;
    case 'text':
      return turnText(op, dir, size);
    case 'brightness':
    // Turned where they are kept (turnLists).
    case 'mask':
    case 'piece':
      return op;
  }
}

/** A drawn shape after a quarter turn: it turns as a mask's does, its gradient too. */
const turnFigure = (f: Figure, dir: TurnDir, size: Size): Figure => turnFill(turnOp(f as MaskOp, dir, size) as Figure, dir * 90);

/** Only words need the photo's shape. */
const SQUARE: Size = { w: 1, h: 1 };

/** The setlist's named masks and pieces after a quarter turn. */
export function turnLists(l: Lists, dir: TurnDir, size: Size = SQUARE): Lists {
  return {
    ...(l.masks ? { masks: l.masks.map((m) => (m.op ? { ...m, op: m.op.map((o) => turnOp(o, dir, size)) } : m)) } : {}),
    ...(l.pieces
      ? {
          pieces: l.pieces.map((p) => ({
            ...p,
            center: pair(p.center, dir),
            ...(p.copy
              ? {
                  copy: p.copy.map((c) => ({
                    ...c,
                    // A distance, not a place: only its direction turns.
                    offset: (dir === 1 ? [0 - c.offset[1], c.offset[0]] : [c.offset[1], 0 - c.offset[0]]) as [number, number],
                    // Left to right is now top to bottom, which is a flip and half a turn.
                    ...(c.flip ? { angle: ((c.angle ?? 0) + 180) % 360 } : {}),
                  })),
                }
              : {}),
          })),
        }
      : {}),
  };
}

/** A mask after a quarter turn. */
export function turnMask(m: Mask, dir: TurnDir, size: Size = SQUARE): Mask {
  return m.op ? { ...m, op: m.op.map((o) => turnOp(o, dir, size)) } : m;
}

/** A pull's strokes and pins after a quarter turn. */
export function turnPull(marks: PullMark[], dir: TurnDir): PullMark[] {
  return marks.map((m) => ('from' in m ? { ...m, from: pair(m.from, dir), to: pair(m.to, dir) } : { ...m, points: turnFlat(m.points, dir) }));
}

/** Steps after a quarter turn: their masks, pulls, words and shapes move. */
export function turnSteps(steps: StepState[], dir: TurnDir, size: Size = SQUARE): StepState[] {
  return steps.map((s) => ({
    ...s,
    ...(s.mask ? { mask: turnMask(s.mask, dir, size) } : {}),
    ...(s.text ? { text: turnText(s.text, dir, size) } : {}),
    ...(s.shape ? { shape: turnFigure(s.shape, dir, size) } : {}),
    ...(s.pull?.length ? { pull: turnPull(s.pull, dir) } : {}),
  }));
}

/** Groups after a quarter turn: a blending group's mask moves. */
export function turnGroups<G extends object>(groups: G[], dir: TurnDir, size: Size = SQUARE): G[] {
  return groups.map((g) => ('mask' in g && g.mask ? { ...g, mask: turnMask(g.mask as Mask, dir, size) } : g));
}
