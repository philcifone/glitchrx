// RX-UI: the panel's width by hand, a near copy of photoRx's.
// The jam panel's width on a desktop, set by dragging its left edge
// (Phil, 2026-12-07). Kept per device in localStorage, as the theme is:
// a convenience, so a blocked or empty store just means the default.

export const DEFAULT_WIDTH = 380;
export const MIN_WIDTH = 320;
/** Never wider than this, nor than leaves the photo `MIN_STAGE` px. */
export const MAX_WIDTH = 760;
export const MIN_STAGE = 360;
const KEY = 'glitchrx.panelWidth';

/** A width kept inside the limits for a window `viewport` px wide. */
export function clampWidth(w: number, viewport: number): number {
  const most = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, viewport - MIN_STAGE));
  return Math.round(Math.min(most, Math.max(MIN_WIDTH, w)));
}

export function savedWidth(): number {
  try {
    const n = Number(localStorage.getItem(KEY));
    return Number.isFinite(n) && n > 0 ? n : DEFAULT_WIDTH;
  } catch {
    return DEFAULT_WIDTH;
  }
}

export function saveWidth(w: number): void {
  try {
    if (w === DEFAULT_WIDTH) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, String(w));
  } catch {
    // Private window or blocked storage: the width lasts this visit.
  }
}
