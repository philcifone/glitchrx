import { describe, expect, it } from 'vitest';
import { nextTurns, turnGroups, turnLists, turnMask, turnPoint, turnPull, turnRect, turnSteps, turnedSize } from './turn';
import type { JamGroup, Lists, Mask, PullMark, StepState } from './types';

describe('quarter turns', () => {
  it('count round and swap the sides on an odd turn', () => {
    expect(nextTurns(0, 1)).toBe(1);
    expect(nextTurns(3, 1)).toBe(0);
    expect(nextTurns(0, -1)).toBe(3);
    expect(turnedSize(600, 400, 1)).toEqual({ w: 400, h: 600 });
    expect(turnedSize(600, 400, 2)).toEqual({ w: 600, h: 400 });
  });

  it('take the left edge to the top, clockwise', () => {
    expect(turnPoint(0, 0.5, 1)).toEqual([0.5, 0]);
    expect(turnPoint(0.5, 0, -1)).toEqual([0, 0.5]);
    // One way and back is where it started.
    const [x, y] = turnPoint(0.2, 0.7, 1);
    expect(turnPoint(x, y, -1)).toEqual([0.2, 0.7]);
  });

  it('move a crop with the photo', () => {
    // The left third of the photo becomes its top third.
    expect(turnRect({ x: 0, y: 0, w: 1 / 3, h: 1 }, 1)).toEqual({ x: 0, y: 0, w: 1, h: 0.333333 });
    const c = { x: 0.1, y: 0.2, w: 0.3, h: 0.4 };
    expect(turnRect(turnRect(c, 1), -1)).toEqual(c);
  });

  it('move masks, pulls and group masks along', () => {
    const mask: Mask = {
      op: [
        { shape: 'linear', mode: 'add', from: [0, 0.5], to: [1, 0.5] },
        { shape: 'rect', mode: 'add', center: [0.25, 0.5], size: [0.2, 0.1] },
        { shape: 'brightness', mode: 'add', low: 0, high: 1, soft: 0 },
      ],
    };
    const turned = turnMask(mask, 1);
    expect(turned.op![0]).toMatchObject({ from: [0.5, 0], to: [0.5, 1] });
    expect(turned.op![1]).toMatchObject({ center: [0.5, 0.25], size: [0.1, 0.2] });
    expect(turned.op![2]).toEqual(mask.op![2]);
    const pull: PullMark[] = [
      { size: 0.1, strength: 1, points: [0, 0, 1, 0] },
      { size: 0.1, from: [0, 1], to: [0.5, 0.5] },
    ];
    expect(turnPull(pull, 1)).toEqual([
      { size: 0.1, strength: 1, points: [1, 0, 1, 1] },
      { size: 0.1, from: [0, 0], to: [0.5, 0.5] },
    ]);
    const steps = [{ uid: 'a', effect: 'echo', seed: '1', params: {}, enabled: true, mask }] as StepState[];
    expect(turnSteps(steps, 1)[0].mask).toEqual(turned);
    const groups = [{ id: 'g', name: 'G', mask }] as unknown as JamGroup[];
    expect(turnGroups(groups, 1)[0].mask).toEqual(turned);
  });
});

const coat: Lists = {
  masks: [{ name: 'Sky' }, { name: 'Coat', op: [{ shape: 'mask', mode: 'subtract', mask: 1 }] }],
  pieces: [{ mask: 2, center: [0.3, 0.4], copy: [{ offset: [0.2, 0.1] }] }],
};

describe('turned lists', () => {
  it('turns with the photo, four turns coming back', () => {
    const once = turnLists(coat, 1);
    // Right becomes down, and down becomes left.
    expect(once.pieces?.[0]).toMatchObject({ center: [0.6, 0.3], copy: [{ offset: [-0.1, 0.2] }] });
    let l = coat;
    for (let i = 0; i < 4; i++) l = turnLists(l, 1);
    expect(l.pieces).toEqual(coat.pieces);
    // A flip stays left to right on the photo as it was, so half a turn joins it.
    const flipped: Lists = { pieces: [{ mask: 1, center: [0.5, 0.5], copy: [{ offset: [0, 0], flip: true, angle: 10 }] }] };
    expect(turnLists(flipped, 1).pieces?.[0].copy?.[0].angle).toBe(190);
    expect(turnLists(turnLists(flipped, 1), -1).pieces?.[0].copy?.[0].angle).toBe(10);
  });
});
