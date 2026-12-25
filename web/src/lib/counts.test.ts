import { describe, expect, it } from 'vitest';
import { countPixels, markPixels, shapes, shared } from './counts';

const px = (...p: [number, number, number][]) => p.flatMap(([r, g, b]) => [r, g, b, 255]);

describe('the picture histogram', () => {
  it('counts each color, and what is lost at either end', () => {
    const c = countPixels(px([0, 1, 0], [255, 10, 10], [100, 100, 100], [0, 0, 90]));
    expect(c.red[0]).toBe(2);
    expect(c.luma[100]).toBe(1);
    expect(c.low).toBe(0.25); // a deep blue still has something in it
    expect(c.high).toBe(0.25); // one channel at its end is enough
  });

  it('marks only what is asked for', () => {
    const p = px([0, 0, 0], [255, 255, 255], [100, 100, 100]);
    const alpha = (show: { low: boolean; high: boolean }) => [...markPixels(p, show)].filter((_, i) => i % 4 === 3);
    expect(alpha({ low: true, high: false })).toEqual([255, 0, 0]);
    expect(alpha({ low: false, high: true })).toEqual([0, 255, 0]);
    expect(alpha({ low: false, high: false })).toEqual([0, 0, 0]);
  });

  it('draws the middle at full height when the ends pile up', () => {
    const v = new Array(256).fill(0);
    v[0] = 1e6;
    for (let i = 100; i < 120; i++) v[i] = 50;
    const heights = shapes([v])[0].slice(1).split('L').map((s) => 100 - Number(s.split(',')[1].replace('Z', '')));
    expect(Math.max(...heights.slice(50, 200))).toBeCloseTo(92, 0);
    expect(Math.max(...heights)).toBeCloseTo(92, 0);
  });

  it('is gray where all three colors are', () => {
    const c = countPixels(px([5, 5, 5], [5, 5, 200]));
    expect(shared(c)[5]).toBe(1);
  });
});
