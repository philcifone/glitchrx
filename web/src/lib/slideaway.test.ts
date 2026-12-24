import { describe, expect, it } from 'vitest';
import { moves } from './slideaway';

const at = (o: Record<string, number>) => new Map(Object.entries(o));
const flat = () => null;

describe('what moves when a step is deleted', () => {
  it('the cards below come up, those above stay', () => {
    expect([...moves(['a', 'c'], flat, at({ a: 0, c: 100 }), at({ a: 0, c: 50 }))]).toEqual([['c', 50]]);
  });

  it('at the end of a scrolled list the cards above come down', () => {
    expect([...moves(['a', 'b'], flat, at({ a: 0, b: 50 }), at({ a: 40, b: 90 }))]).toEqual([
      ['a', -40],
      ['b', -40],
    ]);
  });

  it('a short list losing its last card moves nothing', () => {
    expect(moves(['a', 'b'], flat, at({ a: 0, b: 50 }), at({ a: 0, b: 50 })).size).toBe(0);
  });

  it('a card in a group rides with it, not twice', () => {
    const parent = (t: string) => (t === 'in' ? 'group' : null);
    expect([...moves(['group', 'in'], parent, at({ group: 100, in: 120 }), at({ group: 50, in: 70 }))]).toEqual([['group', 50]]);
  });
});
