import { describe, expect, it } from 'vitest';
import { cleanDevelop, describeDevelop, isAsShot, isRawFormat, rawKind } from './raw';

describe('raw photos', () => {
  it('knows the raw kinds by format and by file name', () => {
    expect(isRawFormat('raf')).toBe(true);
    expect(isRawFormat('dng')).toBe(true);
    expect(isRawFormat('tiff')).toBe(false);
    expect(isRawFormat(undefined)).toBe(false);
    expect(rawKind('DSCF0042.RAF')).toBe('RAF');
    expect(rawKind('IMG_1.cr2')).toBe('CR2');
    expect(rawKind('scan.dng')).toBe('DNG');
    expect(rawKind('DSCF0042.JPG')).toBeNull();
    expect(rawKind('raf')).toBeNull();
  });

  it('names settings as the CLI does', () => {
    expect(describeDevelop({})).toBe('as shot');
    expect(describeDevelop({ version: 1, temperature: 4800, tint: 6, exposure: 0.7, highlights: 60 })).toBe(
      '4800 K, tint +6, +0.7 EV, highlights 60',
    );
    expect(describeDevelop({ exposure: -1.25, shadows: 30 })).toBe('-1.3 EV, shadows 30');
  });

  it('treats as-shot settings as none, and drops what is not a number', () => {
    expect(isAsShot(undefined)).toBe(true);
    expect(isAsShot({ version: 1 })).toBe(true);
    expect(isAsShot({ exposure: 0.5 })).toBe(false);
    expect(isAsShot({ version: 2 })).toBe(false);
    expect(cleanDevelop({ version: 1 })).toBeUndefined();
    expect(cleanDevelop('nope')).toBeUndefined();
    expect(cleanDevelop({ exposure: 0.7, tint: 'x', highlights: 20 })).toEqual({ exposure: 0.7, highlights: 20 });
  });
});
