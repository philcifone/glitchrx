import { expect, test } from 'vitest';
import { lensPart, lensPlace, lensZoom, onPhoto } from './lens';
import { FIT, geometry } from './view';

// A 6000 x 4000 photo on a phone: 100% is about 5 times the fit.
const g = geometry({ w: 400, h: 500 }, { w: 6000, h: 4000 }, 3);

test('it shows 100%, and twice as much once the picture is there', () => {
  expect(lensZoom(FIT, g)).toBe(g.z100);
  expect(lensZoom({ z: g.z100, x: 0.5, y: 0.5 }, g)).toBe(g.z100 * 2);
  expect(lensZoom({ z: g.zMax, x: 0.5, y: 0.5 }, g)).toBe(g.zMax);
});

test('it stands on what it looks at, and never leaves the stage', () => {
  const mid = lensPlace({ x: 0.5, y: 0.5 }, FIT, g);
  expect(mid.at).toEqual({ x: 200, y: 250 });
  expect(mid.u.x).toBeCloseTo(0.5);
  // Zoomed in on the left, the right side is off the screen.
  const off = lensPlace({ x: 1, y: 0.5 }, { z: 4, x: 0.2, y: 0.5 }, g);
  expect(off.at.x).toBe(384);
  expect(off.u.x).toBeLessThan(0.5);
});

test('off the picture, the nearest point of it', () => {
  expect(onPhoto({ x: 200, y: 0 }, FIT, g)).toEqual({ x: 0.5, y: 0 });
});

test('the part it asks for stays on the picture', () => {
  const p = lensPart({ x: 0, y: 1 }, 160, g.z100, g);
  expect(p.x).toBe(0);
  expect(p.y + p.h).toBeCloseTo(1);
  // 160 px of lens and its spare, at 3 device pixels each.
  expect(p.w * 6000).toBeCloseTo(160 * 1.4 * 3);
});
