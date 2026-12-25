import { describe, expect, it } from 'vitest';
import { FIRST_ABOVE, limits, savedShare, shareOf } from './barheight';
import { TAB_FOOT, TAB_HEIGHT } from './edgetab';

describe('the opened bar', () => {
  it('is the share the finger left it at', () => {
    expect(shareOf(300, 600, false)).toBe(0.5);
  });
  it('stays tall enough to read, and lets a phone reach the grabber', () => {
    expect(shareOf(10, 600, false) * 600).toBeCloseTo(limits(600, false).min);
    expect(shareOf(9999, 400, true) * 400).toBeCloseTo(388);
    expect(shareOf(9999, 600, false)).toBe(1);
  });
  it('is half while there is no room to measure', () => {
    expect(shareOf(200, 0, true)).toBe(0.5);
  });
  it('first opens on a phone below the plus, and at half on a desktop', () => {
    expect(savedShare(true)).toBeNull();
    expect(savedShare(false)).toBe(0.5);
    expect(FIRST_ABOVE).toBeLessThan(TAB_FOOT + TAB_HEIGHT / 2 - 11);
  });
});
