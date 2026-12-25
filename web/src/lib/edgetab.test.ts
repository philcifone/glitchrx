import { describe, expect, it } from 'vitest';
import { TAB, TAB_BEND, TAB_HEIGHT, TAB_THICK, bendRadius, clearsTop, crowdsTop, hangingCurve, roomFor, settlesOut, tabPath, tabShape } from './edgetab';

/** The numbers in a path, in order. */
const nums = (d: string) => d.match(/-?\d+(\.\d+)?/g)!.map(Number);

describe('tabPath', () => {
  it('starts and ends on the edge, with its side in between', () => {
    const [x0, y0, ...rest] = nums(tabPath(34, 46, 176));
    expect([x0, y0]).toEqual([34, 0]);
    expect(rest.slice(-2)).toEqual([34, 176]);
    // The straight side: from (0, 46) down to (0, 130).
    expect(tabPath(34, 46, 176)).toContain('0 46 L 0 130');
  });

  it('leaves the edge and meets the side without a corner', () => {
    // First curve: the control point next to the edge lies on it (x = w),
    // the one next to the side lies on the side (x = 0).
    const p = nums(tabPath(34, 46, 176));
    const [c1x, , c2x] = p.slice(2, 5);
    expect(c1x).toBe(34);
    expect(c2x).toBe(0);
  });

  it('follows the width as the tab is pressed in', () => {
    expect(tabPath(TAB.pressed)).toMatch(/^M 27 0 /);
    expect(nums(tabPath(TAB.width)).at(-1)).toBe(TAB_HEIGHT);
  });
});

describe('roomFor', () => {
  it('holds still for the first fifth of a pull, then keeps step', () => {
    expect(roomFor(0)).toBe(0);
    expect(roomFor(0.2)).toBe(0);
    expect(roomFor(0.6)).toBeCloseTo(0.5);
    expect(roomFor(1)).toBe(1);
    expect(roomFor(1.3)).toBe(1);
  });
});

describe('settlesOut', () => {
  it('stays out past 40% of the way, held still', () => {
    expect(settlesOut(0.5, 0)).toBe(true);
    expect(settlesOut(0.3, 0)).toBe(false);
  });

  it('goes the way it was flicked', () => {
    expect(settlesOut(0.1, 0.5)).toBe(true);
    expect(settlesOut(0.9, -0.5)).toBe(false);
  });
});

describe('hanging tabs (the top bar)', () => {
  it('knows the add tab bends at about 28 px', () => {
    expect(TAB_BEND).toBeCloseTo(28.24, 1);
  });

  it('bends exactly as the add tab does, at the top bar depths', () => {
    for (const d of [58, 62, 78, 110]) {
      const { s, k } = hangingCurve(d);
      expect(bendRadius(s, d, k)).toBeCloseTo(TAB_BEND, 6);
      expect(s).toBeLessThanOrEqual(52);
      expect(k).toBeGreaterThanOrEqual(0.55);
      expect(k).toBeLessThanOrEqual(0.9);
    }
  });

  it('runs about as far along the edge as the add tab, not 78 px', () => {
    const { s } = hangingCurve(58);
    expect(s).toBeGreaterThan(40);
    expect(s).toBeLessThan(TAB.flare + 4);
  });

  it('ends its face on the top edge, its side thicker below', () => {
    const { face, line, side } = tabShape(140, 48, { s: 47, k: 0.7 }, false);
    expect(face).toBe('M -8 0 L -8 48 L 93 48 C 125.9 48 107.1 0 140 0 Z');
    expect(line.endsWith(' 140 0')).toBe(true);
    expect(side.startsWith(`M -8 0 L -8 ${48 + TAB_THICK} `)).toBe(true);
    expect(side.endsWith(' 140 0 Z')).toBe(true);
  });

  it('shows its side along the curve too, leaning', () => {
    expect(tabShape(140, 48, { s: 47, k: 0.7 }, true).side.endsWith(' 143.4 0 Z')).toBe(true);
  });
});

describe('crowdsTop', () => {
  it('lets the thin tip beside the cards, not the tab itself', () => {
    expect(crowdsTop(276, 86)).toBe(false); // level with their end
    expect(crowdsTop(254, 86)).toBe(false);
    expect(crowdsTop(253, 86)).toBe(true);
  });
});

describe('clearsTop', () => {
  it('wants a gap between the cards and the tab', () => {
    // The tab's top is 190 above the foot; the cards end 86 down.
    expect(clearsTop(325, 86)).toBe(true);
    expect(clearsTop(300, 86)).toBe(true);
    expect(clearsTop(299, 86)).toBe(false);
  });
  it('is easier with nothing above', () => {
    expect(clearsTop(214, 0)).toBe(true);
  });
});
