import { describe, expect, it } from 'vitest';
import { valueChars } from './rowfit';
import type { ParamInfo } from './types';

const spec = (p: Partial<ParamInfo>) => ({ name: 'x', help: '', default: '0', placement: false, ...p }) as ParamInfo;

describe('the room a value needs', () => {
  it('is the longest its slider can reach, not the one shown', () => {
    expect(valueChars(spec({ kind: 'int', min: -180, max: 180 }), '5')).toBe(4); // -180
    expect(valueChars(spec({ kind: 'float', min: 0, max: 1 }), '1')).toBe(4); // 0.25
  });
  it('counts the unit of a size, the same for every value in it', () => {
    const size = spec({ kind: 'size', default: '20px' });
    expect(valueChars(size)).toBe(6); // 2000px
    expect(valueChars(size, '701px')).toBe(6);
    expect(valueChars(size, '0.5rows')).toBe(8); // 0.01rows
  });
  it('makes room for a longer typed one', () => {
    expect(valueChars(spec({ kind: 'size' }), '123456px')).toBe(8);
  });
  it('leaves out what has no slider', () => {
    expect(valueChars(spec({ kind: 'choice' }), 'a long choice')).toBe(0);
  });
});
