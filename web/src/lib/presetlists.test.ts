import { describe, expect, it } from 'vitest';
import { onlyUsed } from './presetlists';
import type { Lists, StepDto } from './types';

const box = (x: number) => ({ shape: 'rect' as const, mode: 'add' as const, center: [x, 0.5] as [number, number], size: [0.1, 0.1] as [number, number] });
const lists: Lists = {
  masks: [
    { name: 'Sky', op: [box(0.1)] },
    { name: 'Coat', op: [{ shape: 'mask', mode: 'add', mask: 4 }] },
    { name: 'Hat', op: [box(0.3)] },
    { name: 'Under', op: [box(0.4)] },
  ],
  pieces: [
    { mask: 3, center: [0.5, 0.5], copy: [{ offset: [0, 0] }] },
    { mask: 2, center: [0.5, 0.5], copy: [{ offset: [0.2, 0] }] },
  ],
};
const collage: StepDto = { effect: 'collage', seed: '1', params: {}, pieces: [2], order: [[2, 1]] };

describe('presetlists', () => {
  it('keeps what the jams name, through one another, and renumbers', () => {
    const got = onlyUsed(lists, [collage]);
    expect(got.lists.masks?.map((m) => m.name)).toEqual(['Coat', 'Under']);
    expect(got.lists.masks?.[0].op).toEqual([{ shape: 'mask', mode: 'add', mask: 2 }]);
    expect(got.lists.pieces).toEqual([{ mask: 1, center: [0.5, 0.5], copy: [{ offset: [0.2, 0] }] }]);
    expect(got.steps[0]).toMatchObject({ pieces: [1], order: [[1, 1]] });
  });

  it('gives the same wherever the lists came in', () => {
    const later: Lists = {
      masks: [{ name: 'Else', op: [box(0.9)] }, ...lists.masks!.map((m) => (m.name === 'Coat' ? { ...m, op: [{ shape: 'mask' as const, mode: 'add' as const, mask: 5 }] } : m))],
      pieces: [{ mask: 1, center: [0, 0] }, ...lists.pieces!.map((p) => ({ ...p, mask: p.mask + 1 }))],
    };
    expect(onlyUsed(later, [{ ...collage, pieces: [3], order: [[3, 1]] }])).toEqual(onlyUsed(lists, [collage]));
  });

  it('leaves jams without any alone', () => {
    const echo: StepDto = { effect: 'echo', seed: '1', params: {} };
    expect(onlyUsed(lists, [echo])).toEqual({ lists: {}, steps: [echo] });
  });
});
