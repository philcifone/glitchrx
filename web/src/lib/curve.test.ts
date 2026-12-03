import { describe, expect, it } from 'vitest';
import {
  MAX_POINTS,
  curveFn,
  eqDb,
  eqSize,
  formatCurve,
  formatDb,
  formatSize,
  parseCurve,
  withPoint,
  withoutPoints,
} from './curve';

describe('eq curves', () => {
  it('runs from broad to fine across, and 128 is no change', () => {
    expect(eqSize(0)).toBe(4096);
    expect(eqSize(255)).toBeCloseTo(0.5, 10);
    expect(eqDb(128)).toBe(0);
    expect(eqDb(0)).toBe(-24);
    expect(formatSize(eqSize(196))).toBe('4.0');
    expect(formatDb(eqDb(208))).toBe('+15.0');
    expect(formatDb(0)).toBe('0.0');
  });
});

describe('curves', () => {
  it('reads and writes the core text form', () => {
    expect(parseCurve('0:0/64:52/192:204/255:255')).toEqual([
      [0, 0],
      [64, 52],
      [192, 204],
      [255, 255],
    ]);
    expect(
      formatCurve([
        [0, 10],
        [255, 200.4],
      ]),
    ).toBe('0:10/255:200');
    for (const bad of ['0:0', '0:0/0:5', '10:0/5:5', '0:0/256:1', '0:0,255:255', '']) {
      expect(parseCurve(bad)).toBeNull();
    }
  });

  it('passes through its points, rises with them, and is flat outside', () => {
    const p = parseCurve('20:10/50:150/60:155/230:240')!;
    const f = curveFn(p);
    for (const [x, y] of p) expect(f(x)).toBeCloseTo(y, 9);
    let last = -1;
    for (let x = 0; x <= 255; x += 0.5) {
      expect(f(x)).toBeGreaterThanOrEqual(last - 1e-9);
      last = f(x);
    }
    expect(f(0)).toBe(10);
    expect(f(255)).toBe(240);
  });
});

describe('adding and removing points', () => {
  const line = parseCurve('0:0/255:255')!;

  it('puts a tap near the line on it, leaving the shape alone', () => {
    const r = withPoint(line, [100, 108])!;
    expect(r.index).toBe(1);
    const [x, y] = r.pts[1];
    expect(y).toBe(x); // on the diagonal
    expect(Math.abs(x - 104)).toBeLessThanOrEqual(1); // the nearest spot, not straight down
  });

  it('puts a tap away from the line where it landed', () => {
    const r = withPoint(line, [100, 160])!;
    expect(r.pts).toEqual([
      [0, 0],
      [100, 160],
      [255, 255],
    ]);
  });

  it('finds the line beside a steep stretch', () => {
    // Nearly vertical from 120 to 130: a tap 8 to the side of it is on it.
    const steep = parseCurve('0:0/120:20/130:235/255:255')!;
    const r = withPoint(steep, [117, 128])!;
    const [x, y] = r.pts[r.index];
    expect(Math.abs(curveFn(steep)(x) - y)).toBeLessThanOrEqual(0.5);
  });

  it('refuses a second point at the same input, and past the limit', () => {
    expect(withPoint(line, [0, 120])).toBeNull();
    const full = Array.from({ length: MAX_POINTS }, (_, i) => [i * 17, i * 17] as [number, number]);
    expect(withPoint(full, [9, 200])).toBeNull();
  });

  it('removes several at once, keeping two at least', () => {
    const p = parseCurve('0:0/64:40/128:150/255:255')!;
    expect(withoutPoints(p, [1, 2])).toEqual([
      [0, 0],
      [255, 255],
    ]);
    expect(withoutPoints(p, [0, 1, 2])).toBeNull();
  });
});
