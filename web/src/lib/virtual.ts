// RX-UI: the rows in view, from photoRx's virtual.ts.
// The arithmetic behind Open's virtualized grid (0.10.1): only the rows
// in view are drawn, so a folder of thousands of photos costs no more
// than a screenful. `visibleRows` is photoRx's (web/src/lib/virtual.ts,
// its grid's); `columnsFor` matches Open's own cells.

/** Columns for a grid `width` px wide, as CSS `repeat(auto-fill,
 *  minmax(min, 1fr))` with `gap` between cells would give. */
export function columnsFor(width: number, min: number, gap: number): number {
  if (width <= 0) return 1;
  return Math.max(1, Math.floor((width + gap) / (min + gap)));
}

/** Which rows to draw: those overlapping the view, plus `overscan` more
 *  each way so a quick scroll does not show blank rows. `top` is how far
 *  the view's top edge is below the grid's top (negative when the grid
 *  starts lower down the page). `end` is exclusive. */
export function visibleRows(
  top: number,
  height: number,
  rowHeight: number,
  rows: number,
  overscan: number,
): { start: number; end: number } {
  if (rows === 0 || rowHeight <= 0) return { start: 0, end: Math.min(rows, 1) };
  const start = Math.max(0, Math.floor(top / rowHeight) - overscan);
  const end = Math.min(rows, Math.ceil((top + Math.max(height, 0)) / rowHeight) + overscan);
  return { start: Math.min(start, end), end };
}
