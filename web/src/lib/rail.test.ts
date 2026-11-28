import { describe, expect, it } from 'vitest';
import { menuTop } from './rail';

describe('menuTop', () => {
  it('puts the first effect level with its group', () => {
    // Group at 300, first row 36 below the menu's top: the menu at 264.
    expect(menuTop(300, 36, 200, 700)).toBe(264);
  });

  it('moves up to stay inside the rail', () => {
    // A 400 tall menu from a group near the foot: its bottom at 700 - 8.
    expect(menuTop(600, 36, 400, 700)).toBe(292);
  });

  it('never goes above the top margin, and scrolls if taller than the rail', () => {
    expect(menuTop(10, 36, 200, 700)).toBe(8);
    expect(menuTop(300, 36, 900, 700)).toBe(8);
  });
});
