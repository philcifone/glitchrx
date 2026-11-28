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
  const k = 0.55; // how far along the S each control point sits
  return (
    `M ${n(w)} 0 C ${n(w)} ${n(k * s)} 0 ${n((1 - k) * s)} 0 ${n(s)} ` +
    `L 0 ${n(h - s)} C 0 ${n(h - (1 - k) * s)} ${n(w)} ${n(h - k * s)} ${n(w)} ${n(h)} Z`
  );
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
