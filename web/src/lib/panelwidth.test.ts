import { describe, expect, it } from 'vitest';
import { clampWidth, MAX_WIDTH, MIN_WIDTH } from './panelwidth';

describe('the panel width', () => {
  it('stays inside its limits and leaves the photo room', () => {
    expect(clampWidth(100, 1600)).toBe(MIN_WIDTH);
    expect(clampWidth(5000, 2400)).toBe(MAX_WIDTH);
    expect(clampWidth(700, 1000)).toBe(640);
    expect(clampWidth(500.4, 1600)).toBe(500);
    // A narrow window still allows the least width.
    expect(clampWidth(500, 600)).toBe(MIN_WIDTH);
  });
});
