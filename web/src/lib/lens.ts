// RX-UI: the standing lens's arithmetic, the same in photoRx.
// The lens that stands on the photo (hold the zoom key): how much it enlarges,
// where it stands and which part it needs sharp. Pure, for its test; drawn by
// components/Lens.svelte.

import { placement, toPhoto, type Geometry, type Point, type Rect, type View } from './view';

/** More than the lens shows is asked for, so a short drag stays sharp. */
export const SPARE = 1.4;
/** Its middle stays this far inside the stage, so it can always be grabbed. */
const EDGE = 16;

/** The zoom inside it: 100%, or twice the picture's once that is there. */
export function lensZoom(v: View, g: Geometry): number {
  return Math.min(g.zMax, v.z < g.z100 * 0.7 ? g.z100 : v.z * 2);
}

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

/** Where it stands on the stage, looking at `u` (shares of the picture), and
 *  what is under it there: `u`, unless a pan took that off the screen. */
export function lensPlace(u: Point, v: View, g: Geometry): { at: Point; u: Point } {
  const r = placement(v, g);
  const at = {
    x: clamp(r.x + u.x * r.w, EDGE, Math.max(EDGE, g.box.w - EDGE)),
    y: clamp(r.y + u.y * r.h, EDGE, Math.max(EDGE, g.box.h - EDGE)),
  };
  return { at, u: onPhoto(at, v, g) };
}

/** The picture point under stage point `p`, or the nearest one there is. */
export function onPhoto(p: Point, v: View, g: Geometry): Point {
  const u = toPhoto(p, v, g);
  return { x: clamp(u.x, 0, 1), y: clamp(u.y, 0, 1) };
}

/** The part of the picture to have sharp for a lens `size` CSS pixels wide at
 *  zoom `z`, in shares of it. */
export function lensPart(u: Point, size: number, z: number, g: Geometry): Rect {
  const w = Math.min(1, (size * SPARE) / (g.fit.w * z));
  const h = Math.min(1, (size * SPARE) / (g.fit.h * z));
  return { x: clamp(u.x - w / 2, 0, 1 - w), y: clamp(u.y - h / 2, 0, 1 - h), w, h };
}
