import { describe, expect, it } from 'vitest';
import { encodingFamilies, familyOf, switchFamily } from './encoding';

const SERVER = ['u8', 's8', 's16le', 's16be', 's24le', 's24be', 'ulaw', 'alaw'];

describe('encodings by size', () => {
  it('groups the server list into sizes, in order', () => {
    const f = encodingFamilies(SERVER);
    expect(f.map((x) => x.label)).toEqual(['8-bit', '16-bit', '24-bit', 'Law']);
    expect(f[0].members).toEqual([
      { id: 'u8', label: 'Unsigned' },
      { id: 's8', label: 'Signed' },
    ]);
    expect(f[3].members.map((m) => m.label)).toEqual(['μ-law', 'A-law']);
  });

  it('names its size from the encoding', () => {
    expect(familyOf('s24be')).toBe('24');
    expect(familyOf('alaw')).toBe('law');
    expect(familyOf('f32')).toBe('other');
  });

  it('keeps an encoding it does not know, under Other', () => {
    const f = encodingFamilies([...SERVER, 'f32']);
    expect(f.at(-1)).toEqual({ id: 'other', label: 'Other', choice: 'Encoding', members: [{ id: 'f32', label: 'f32' }] });
  });

  it('keeps the place in the row on moving to another size', () => {
    const f = encodingFamilies(SERVER);
    expect(switchFamily('s8', f[1], f)).toBe('s16be');
    expect(switchFamily('s24le', f[3], f)).toBe('ulaw');
    expect(switchFamily('nonsense', f[2], f)).toBe('s24le');
  });
});
