// The add tab's shape and gesture rules (D-86), kept apart from its
// component (EdgeTab.svelte) so they can be tested.

/**
 * Sizes in px: the tab's width at rest and pressed in, how far each end's
 * S runs along the edge, the straight side between the two, and the
 * sliver left showing when it is tucked away (Phil's picks, 2026-11-27
 * and 28: taller and thinner, with the longer ends).
 */
export const TAB = { width: 34, pressed: 27, flare: 46, side: 84, sliver: 3 } as const;

/** The tab's whole height, its ends included. */
export const TAB_HEIGHT = 2 * TAB.flare + TAB.side;

/** Two decimals are plenty for a path, and keep it short. */
const n = (v: number) => +v.toFixed(2);

/**
 * The tab's outline, its right side on the screen edge (x = w), h tall.
 *
 * Each end is one cubic Bezier from the edge to the tab's side. Both of
 * its control points lie straight along the edge and the side, so the
 * curve leaves the edge tangent to it and arrives tangent to the side:
 * no corner anywhere, which is what makes the tab look grown out of the
 * edge rather than stuck on it. CSS border-radius only rounds corners
 * outwards, so the shape is an SVG path.
 */
export function tabPath(w: number, s: number = TAB.flare, h: number = TAB_HEIGHT): string {
  const k = K;
  return (
    `M ${n(w)} 0 C ${n(w)} ${n(k * s)} 0 ${n((1 - k) * s)} 0 ${n(s)} ` +
    `L 0 ${n(h - s)} C 0 ${n(h - (1 - k) * s)} ${n(w)} ${n(h - k * s)} ${n(w)} ${n(h)} Z`
  );
}

/** How far along the S each control point sits, in the add tab's ends. */
const K = 0.55;

/**
 * The radius of the bend at either end of an S whose control points lie
 * k of the way along its tangents, over `s` px along the edge and `d` px
 * out from it. A cubic Bezier's curvature at its start is
 * 2/3 x (the turn from its first control leg to its second) / (the first
 * leg's length)^3, which here comes to 2d / (3 k^2 s^2).
 */
export function bendRadius(s: number, d: number, k: number = K): number {
  return (3 * k * k * s * s) / (2 * d);
}

/**
 * The add tab's corners: the radius of the bends at the ends of its S
 * (about 28 px). The top bar's tabs match it (Phil, 2026-11-30).
 */
export const TAB_BEND = bendRadius(TAB.flare, TAB.width);

/**
 * The S at the inner end of a tab that hangs `d` px down from the top edge
 * (the top bar's name and Export tabs), shaped to bend exactly as the add
 * tab's corners do. It is deeper than the add tab is wide, so copying the
 * add tab's S at scale would run far along the bar (78 px for a 58 px
 * tab); instead its control points sit further along their tangents (k up
 * from 0.55), which keeps the corners as round and the run short. The run
 * is capped at `max` px (deep tabs: behind the status bar on a home-screen
 * app), with k raised further to keep the corners, up to 0.9.
 */
export function hangingCurve(d: number, max = 52): { s: number; k: number } {
  const radius = TAB_BEND;
  const prefer = 0.7;
  const s = Math.min(max, Math.sqrt((2 * d * radius) / (3 * prefer * prefer)));
  const k = Math.min(0.9, Math.sqrt((2 * d * radius) / (3 * s * s)));
  return { s, k };
}

/**
 * The curve of a hanging tab, in a box s + 1 wide and d deep: down the
 * left side (the flat part's end) to the foot, then the S up to the top
 * edge at the right. Its control points lie along the foot and the edge,
 * so there is no corner at either end. The extra pixel overlaps the flat
 * part, so no seam shows. A tab on the right mirrors it.
 */
export function hangingPath(d: number, s: number, k: number): string {
  return `M 0 0 L 0 ${n(d)} L 1 ${n(d)} C ${n(1 + k * s)} ${n(d)} ${n(1 + (1 - k) * s)} 0 ${n(s + 1)} 0 Z`;
}

/**
 * How much room the jam cards make for the tab while it is dragged, from
 * how far out it is (both 0 to 1): none for the first fifth of a pull,
 * while the tab is only a hint, then in step with it over the rest.
 */
export function roomFor(reveal: number): number {
  return Math.min(1, Math.max(0, (reveal - 0.2) / 0.8));
}

/** A flick faster than this (px per ms) decides the way on its own. */
const FLICK = 0.3;

/**
 * Where a tab let go of settles: out (true) or tucked away. `velocity` is
 * in px per ms, positive towards the middle of the screen. A flick goes
 * the way it was thrown; otherwise the tab stays out once past 40% of the
 * way.
 */
export function settlesOut(reveal: number, velocity: number): boolean {
  if (velocity > FLICK) return true;
  if (velocity < -FLICK) return false;
  return reveal > 0.4;
}
