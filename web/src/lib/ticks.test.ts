import { describe, expect, it } from 'vitest';
import { ticks } from './ticks';

describe('ticks', () => {
  it('sets backticked names apart', () => {
    expect(ticks('a `delay` of `0.5`')).toEqual([
      { text: 'a ', code: false },
      { text: 'delay', code: true },
      { text: ' of ', code: false },
      { text: '0.5', code: true },
    ]);
  });

  it('leaves plain text and an unclosed tick alone', () => {
    expect(ticks('plain')).toEqual([{ text: 'plain', code: false }]);
    expect(ticks('a `b and c')).toEqual([{ text: 'a `b and c', code: false }]);
  });
});
