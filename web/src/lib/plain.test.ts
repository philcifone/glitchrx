import { describe, expect, it } from 'vitest';
import { showsHelp } from './plain';

describe('which jams explain their settings', () => {
  it('leaves the common photo tools without the (i)', () => {
    for (const e of ['lighting', 'levels', 'balance', 'hsl']) expect(showsHelp(e)).toBe(false);
  });
  it('keeps it on every other jam', () => {
    for (const e of ['echo', 'curves', 'invert', 'collage', undefined]) expect(showsHelp(e)).toBe(true);
  });
});
