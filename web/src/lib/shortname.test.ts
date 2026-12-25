import { describe, expect, it } from 'vitest';
import { splitName } from './shortname';

describe('splitName', () => {
  it('leaves a camera name whole', () => {
    expect(splitName('DSCF2041.JPG')).toEqual(['', 'DSCF2041.JPG']);
  });
  it('keeps the number and the ending of a long one', () => {
    expect(splitName('2026-10-04 ridge walk DSCF2043-2.JPG')).toEqual(['2026-10-04 ridge walk ', 'DSCF2043-2.JPG']);
  });
  it('never cuts a character in half', () => {
    const [a, b] = splitName('\u{1F304}'.repeat(20));
    expect([...a].length).toBe(6);
    expect([...b].length).toBe(14);
  });
});
