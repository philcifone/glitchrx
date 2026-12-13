import { describe, expect, it } from 'vitest';
import { columnsFor, visibleRows } from './virtual';

describe('virtual grid', () => {
  it('columns as auto-fill would lay them out', () => {
    expect(columnsFor(0, 120, 12)).toBe(1);
    // 120 px cells and 12 px gaps: 3 fit in 384, not in 383.
    expect(columnsFor(384, 120, 12)).toBe(3);
    expect(columnsFor(383, 120, 12)).toBe(2);
    expect(columnsFor(100, 120, 12)).toBe(1);
  });

  it('rows in view plus overscan', () => {
    // 100 rows of 200 px, a 1000 px view scrolled to row 10.
    expect(visibleRows(2000, 1000, 200, 100, 3)).toEqual({ start: 7, end: 18 });
    // At the top.
    expect(visibleRows(0, 1000, 200, 100, 3)).toEqual({ start: 0, end: 8 });
    // Grid starts below the view's top (folders above it).
    expect(visibleRows(-300, 1000, 200, 100, 3)).toEqual({ start: 0, end: 7 });
    // At the end.
    expect(visibleRows(19500, 1000, 200, 100, 3)).toEqual({ start: 94, end: 100 });
    // Nothing measured yet: draw one row so it can be measured.
    expect(visibleRows(0, 1000, 0, 100, 3)).toEqual({ start: 0, end: 1 });
  });
});
