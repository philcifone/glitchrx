import { describe, expect, it } from 'vitest';
import { joinLists, listsOf } from './lists';
import { turnLists } from './turn';
import type { Lists, StepDto } from './types';

const coat: Lists = {
  masks: [{ name: 'Sky' }, { name: 'Coat', op: [{ shape: 'mask', mode: 'subtract', mask: 1 }] }],
  pieces: [{ mask: 2, center: [0.3, 0.4], copy: [{ offset: [0.2, 0.1] }] }],
};

describe('lists', () => {
  it('leaves empty lists out', () => {
    expect(listsOf({ masks: [], pieces: [] })).toEqual({});
  });

  it('joins two setlists, and what comes still names its own', () => {
    const { lists, moved } = joinLists(coat, coat);
    expect(lists.masks?.map((m) => m.name)).toEqual(['Sky', 'Coat', 'Sky', 'Coat']);
    expect(lists.masks?.[3].op).toEqual([{ shape: 'mask', mode: 'subtract', mask: 3 }]);
    expect(lists.pieces?.map((p) => p.mask)).toEqual([2, 4]);
    const step: StepDto = {
      effect: 'collage',
      seed: '1',
      params: {},
      pieces: [1],
      order: [[1, 1]],
      // One of the newer parts, which rx-ui's own types do not have yet.
      mask: { op: [{ shape: 'piece', mode: 'add', piece: 1, which: 'original' }] },
    };
    expect(moved(step)).toMatchObject({ pieces: [2], order: [[2, 1]], mask: { op: [{ piece: 2, which: 'original' }] } });
  });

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
