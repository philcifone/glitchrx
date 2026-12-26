import { describe, expect, it } from 'vitest';
import { hoverSpeed } from './hoverscroll';

describe('hoverSpeed', () => {
  it('holds still in the middle, where the buttons are clicked', () => {
    expect(hoverSpeed(150, 300)).toBe(0);
    expect(hoverSpeed(60, 300)).toBe(0);
  });

  it('moves towards the end the mouse is at, faster nearer the edge', () => {
    expect(hoverSpeed(5, 300)).toBeLessThan(hoverSpeed(30, 300));
    expect(hoverSpeed(30, 300)).toBeLessThan(0);
    expect(hoverSpeed(295, 300)).toBeGreaterThan(0);
  });

  it('keeps a still middle in a very narrow row', () => {
    expect(hoverSpeed(50, 100)).toBe(0);
    expect(hoverSpeed(2, 100)).toBeLessThan(0);
  });
});
