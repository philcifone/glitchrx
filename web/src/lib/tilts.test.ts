import { describe, expect, it } from 'vitest';
import { LEVEL, mapPoint, tiltMatrix } from 'rx-ui/tilt';
import { cleanFrame, frameOf, moveTilted, photoTilt, tiltsResult, turnFrame } from './tilts';
import type { MaskOp } from './types';

const SIZE = { w: 300, h: 200 };
const ANGLE = { ...LEVEL, angle: 10 };
const LEAN = { angle: 0, vertical: 40, horizontal: -15 };

describe('the frame', () => {
  it('says only what is set', () => {
    expect(frameOf(0, LEVEL, true)).toBeUndefined();
    expect(frameOf(1, LEVEL, true)).toEqual({ turns: 1 });
    expect(frameOf(0, ANGLE, true)).toEqual({ angle: 10, on: 'photo' });
    expect(frameOf(0, ANGLE, false)).toEqual({ angle: 10 });
  });

  it('is read in range', () => {
    expect(cleanFrame({ turns: 7, angle: 90, vertical: NaN } as never)).toEqual({ angle: 45 });
    expect(cleanFrame(undefined)).toBeUndefined();
  });

  it('is of the result unless it says the photo', () => {
    expect(photoTilt({ angle: 3 })).toEqual(LEVEL);
    expect(tiltsResult({ angle: 3 })).toBe(true);
    expect(tiltsResult({ angle: 3, on: 'photo' })).toBe(false);
    expect(tiltsResult({ turns: 1 })).toBe(false);
  });

  it('turns with the photo', () => {
    const f = { angle: 3, vertical: 20, on: 'photo' as const };
    expect(turnFrame(f, 1)).toEqual({ turns: 1, angle: 3, horizontal: 20, on: 'photo' });
    expect(turnFrame(turnFrame(f, 1), -1)).toEqual(f);
  });
});

/** One part, moved from level to `to`. */
const moved = (op: MaskOp, to = ANGLE) => moveTilted({ steps: [{ mask: { op: [op] } }] }, LEVEL, to, SIZE).steps[0].mask!.op![0];
const at = (to: typeof LEVEL, x: number, y: number) => {
  const [px, py] = mapPoint(tiltMatrix(to, SIZE.w, SIZE.h), x * SIZE.w, y * SIZE.h);
  return [px / SIZE.w, py / SIZE.h];
};
const close = (got: number[], want: number[], places = 5) => want.forEach((v, i) => expect(got[i]).toBeCloseTo(v, places));

describe('what lies on the photo', () => {
  it('stays on it when it is straightened, its shapes their own', () => {
    const rect = moved({ shape: 'rect', mode: 'add', center: [0.3, 0.6], size: [0.2, 0.1], angle: 5 });
    if (rect.shape !== 'rect') throw new Error(rect.shape);
    close(rect.center, at(ANGLE, 0.3, 0.6));
    expect(rect.angle).toBe(15);
    // Enlarged as the photo is, to fill its frame.
    expect(rect.size[0]).toBeGreaterThan(0.2);
    expect(rect.size[0] / rect.size[1]).toBeCloseTo(2, 4);
    const back = moveTilted({ steps: [{ mask: { op: [rect] } }] }, ANGLE, LEVEL, SIZE).steps[0].mask!.op![0];
    expect(back).toMatchObject({ shape: 'rect', angle: 5 });
    close((back as typeof rect).size, [0.2, 0.1]);
  });

  it('is moved by its points in perspective, a rectangle as a path', () => {
    const path = moved({ shape: 'rect', mode: 'subtract', center: [0.5, 0.5], size: [0.2, 0.1], opacity: 0.5 }, LEAN);
    expect(path).toMatchObject({ shape: 'path', mode: 'subtract', opacity: 0.5 });
    expect(path).not.toHaveProperty('size');
    // Its top left corner: 0.1 of the long side left, 0.05 up.
    close((path as { points: number[][] }).points[0], at(LEAN, 0.5 - 0.1, 0.5 - (0.05 * 300) / 200));
    const line = moved({ shape: 'linear', mode: 'add', from: [0.1, 0.2], to: [0.9, 0.7] }, LEAN) as { from: number[]; to: number[] };
    close(line.from, at(LEAN, 0.1, 0.2));
    close(line.to, at(LEAN, 0.9, 0.7));
  });

  it('takes the nearest ellipse', () => {
    const e = moved({ shape: 'ellipse', mode: 'add', center: [0.4, 0.4], size: [0.1, 0.04], angle: 30, feather: 0.01 }, LEAN);
    if (e.shape !== 'ellipse') throw new Error(e.shape);
    close(e.center, at(LEAN, 0.4, 0.4));
    // The end of its long axis is on the new one, to a pixel.
    const a = (30 * Math.PI) / 180;
    const [x, y] = at(LEAN, 0.4 + 0.05 * Math.cos(a), 0.4 + (0.05 * Math.sin(a) * 300) / 200);
    const [dx, dy] = [(x - e.center[0]) * 300, (y - e.center[1]) * 200];
    const b = (e.angle! * Math.PI) / 180;
    const [u, v] = [dx * Math.cos(b) + dy * Math.sin(b), dy * Math.cos(b) - dx * Math.sin(b)];
    expect((u / (e.size[0] * 150)) ** 2 + (v / (e.size[1] * 150)) ** 2).toBeCloseTo(1, 0);
    expect(e.feather).toBeGreaterThan(0.01);
  });

  it('takes pulls, pieces and named masks along', () => {
    const r = moveTilted(
      {
        steps: [{ pull: [{ size: 0.2, from: [0.5, 0.5] as [number, number], to: [0.6, 0.5] as [number, number] }] }],
        masks: [{ name: 'Sky', op: [{ shape: 'path', mode: 'add', points: [[0.1, 0.1], [0.2, 0.3, 0.25, 0.35]] }] }],
        pieces: [{ mask: 1, center: [0.4, 0.4] as [number, number], copy: [{ offset: [0.2, 0] as [number, number], flip: true, angle: 0 }] }],
      },
      LEVEL,
      ANGLE,
      SIZE,
    );
    close((r.steps[0].pull![0] as { to: number[] }).to, at(ANGLE, 0.6, 0.5));
    close((r.masks![0].op![0] as { points: number[][] }).points[1].slice(2), at(ANGLE, 0.25, 0.35));
    const [c, to] = [r.pieces![0].center, at(ANGLE, 0.6, 0.4)];
    close([c[0] + r.pieces![0].copy![0].offset[0], c[1] + r.pieces![0].copy![0].offset[1]], to);
    expect(r.pieces![0].copy![0].angle).toBe(20);
  });

  it('is left alone when the photo stays', () => {
    const r = { steps: [] };
    expect(moveTilted(r, ANGLE, { ...ANGLE }, SIZE)).toBe(r);
  });
});
