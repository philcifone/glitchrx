import { describe, expect, it } from 'vitest';
import { layoutLabel, layoutName, parseLayout } from './layout';

describe('pixel layout names', () => {
  it('read back as written', () => {
    for (const s of ['normal', 'planar', 'bmp', 'bmp+nopad', 'bmp+8bit', 'bmp+8bit+unsorted', 'bmp+8bit+unsorted+nopad'])
      expect(layoutName(parseLayout(s))).toBe(s);
  });

  it('drop unsorted without the palette', () => {
    expect(layoutName({ ...parseLayout('bmp+8bit+unsorted'), palette: false })).toBe('bmp');
    expect(parseLayout('bmp+unsorted').unsorted).toBe(false);
  });

  it('read for people', () => {
    expect(layoutLabel('bmp+8bit+unsorted+nopad')).toBe('BMP, 8-bit unsorted, no padding');
    expect(layoutLabel('bmp+8bit')).toBe('BMP, 8-bit');
  });
});
