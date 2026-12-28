import { describe, expect, it } from 'vitest';
import { DEFAULT_PREFS, carriesLocation, cleanPrefs, isLossy, optionsOf } from './exportprefs';

describe('export settings', () => {
  it('cleans what storage held', () => {
    expect(cleanPrefs(null)).toEqual(DEFAULT_PREFS);
    expect(cleanPrefs({ format: 'gif', kind: 'project', avifSpeed: 40, webpQuality: 33.4, webpLossless: 'yes' })).toEqual({
      ...DEFAULT_PREFS,
      avifSpeed: 10,
      webpQuality: 33,
    });
  });

  it('sends only what applies to the format', () => {
    const p = { ...DEFAULT_PREFS, jpegQuality: 80, webpQuality: 70, avifQuality: 50, avifSpeed: 9 };
    expect(optionsOf(p, 'tiff')).toEqual({ format: 'tiff' });
    expect(optionsOf(p, 'jpeg')).toEqual({ format: 'jpeg', quality: 80 });
    expect(optionsOf(p, 'webp')).toEqual({ format: 'webp', quality: 70 });
    expect(optionsOf({ ...p, webpLossless: true }, 'webp')).toEqual({ format: 'webp', lossless: true });
    expect(optionsOf(p, 'avif')).toEqual({ format: 'avif', quality: 50, speed: 9 });
  });

  it('knows which settings lose detail', () => {
    expect(isLossy(DEFAULT_PREFS, 'png')).toBe(false);
    expect(isLossy({ ...DEFAULT_PREFS, webpLossless: true }, 'webp')).toBe(false);
    expect(isLossy(DEFAULT_PREFS, 'webp')).toBe(true);
    expect(isLossy(DEFAULT_PREFS, 'avif')).toBe(true);
  });
});

describe('project exports', () => {
  it('send no encoder settings', () => {
    const p = { ...DEFAULT_PREFS, jpegQuality: 50 };
    expect(optionsOf(p, 'glrx')).toEqual({ format: 'tiff', project: true });
    expect(isLossy(p, 'glrx')).toBe(false);
  });
});

describe('location (D-109)', () => {
  it('is off by default and sent only where it can go', () => {
    expect(DEFAULT_PREFS.location).toBe(false);
    expect(cleanPrefs({ location: 'yes' }).location).toBe(false);
    expect(cleanPrefs({ location: true }).location).toBe(true);
    const on = { ...DEFAULT_PREFS, location: true };
    expect(optionsOf(on, 'jpeg')).toEqual({ format: 'jpeg', quality: 95, location: true });
    expect(optionsOf(on, 'png')).toEqual({ format: 'png', location: true });
    expect(optionsOf(on, 'tiff')).toEqual({ format: 'tiff', location: true });
    expect(optionsOf(on, 'dng')).toEqual({ format: 'dng', location: true });
    expect(optionsOf(on, 'glrx')).toEqual({ format: 'tiff', project: true, location: true });
    // WebP and AVIF carry no metadata: nothing sent, the switch greyed.
    expect(optionsOf(on, 'webp')).toEqual({ format: 'webp', quality: 90 });
    expect(optionsOf(on, 'avif')).toEqual({ format: 'avif', quality: 80, speed: 6 });
    expect(carriesLocation('avif')).toBe(false);
    expect(carriesLocation('glrx')).toBe(true);
  });
});
