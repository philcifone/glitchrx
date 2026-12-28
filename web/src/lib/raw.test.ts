import { describe, expect, it } from 'vitest';
import { cleanDevelop, describeDevelop, isAsShot, isRawFormat, loadedDevelop, rawKind } from './raw';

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
    expect(describeDevelop({ version: 2, temperature: 4800, tint: 6, exposure: 0.7, highlights: -60 })).toBe(
      '4800 K, tint +6, +0.7 EV, highlights -60',
    );
    // Version 1's Highlights ran the other way.
    expect(describeDevelop({ version: 1, highlights: 60 })).toBe('highlights -60');
    expect(describeDevelop({ version: 2, exposure: -1.5, shadows: 30 })).toBe('-1.5 EV, shadows +30');
    expect(describeDevelop({ version: 2, noise: 30, vibrance: 20, curve: '0:0/255:255', rebuild_highlights: true })).toBe(
      'curve, rebuilt highlights, noise 30, vibrance +20',
    );
    expect(describeDevelop({ version: 4, color_noise: 0 })).toBe('color noise 0');
  });

  it('treats as-shot settings as none, upgrades version 1, and drops what is not a setting', () => {
    expect(isAsShot(undefined)).toBe(true);
    expect(isAsShot({ version: 1 })).toBe(true);
    expect(isAsShot({ version: 2 })).toBe(true);
    expect(isAsShot({ exposure: 0.5 })).toBe(false);
    expect(isAsShot({ rebuild_highlights: true })).toBe(false);
    expect(cleanDevelop({ version: 1 })).toBeUndefined();
    expect(cleanDevelop('nope')).toBeUndefined();
    // A later version is a look of its own, so it stays, alone too.
    expect(cleanDevelop({ version: 4 })).toEqual({ version: 4 });
    expect(cleanDevelop({ version: 3, highlights: 20 })).toEqual({ version: 3, highlights: 20 });
    expect(isAsShot({ version: 4, color_noise: 0 })).toBe(false);
    // No version is version 1, as rx-raw reads it.
    expect(cleanDevelop({ exposure: 0.7, tint: 'x', highlights: 20 })).toEqual({ version: 2, exposure: 0.7, highlights: -20 });
    expect(cleanDevelop({ version: 1, highlights: 60 })).toEqual({ version: 2, highlights: -60 });
    expect(cleanDevelop({ version: 2, sharpen: 40, curve: '0:0/255:255', rebuild_highlights: true, junk: 1 })).toEqual({
      version: 2,
      sharpen: 40,
      curve: '0:0/255:255',
      rebuild_highlights: true,
    });
  });

  it('keeps a photo\'s look when a setlist comes in, and gives an old edit its own', () => {
    // From elsewhere: only real settings count.
    expect(loadedDevelop(undefined, false, 4)).toBeUndefined();
    expect(loadedDevelop({ version: 4 }, false, 2)).toBeUndefined();
    expect(loadedDevelop({ version: 2, exposure: 1 }, false, 4)).toEqual({ version: 2, exposure: 1 });
    // This photo's: from before versions were recorded, or as it says.
    expect(loadedDevelop(undefined, true, 4)).toEqual({ version: 2 });
    expect(loadedDevelop(undefined, true, 2)).toBeUndefined();
    expect(loadedDevelop({ version: 4 }, true, 4)).toBeUndefined();
    // Not a raw: nothing to say.
    expect(loadedDevelop(undefined, true, undefined)).toBeUndefined();
  });
});
