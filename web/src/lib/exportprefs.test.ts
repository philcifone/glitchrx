import { describe, expect, it } from 'vitest';
import { DEFAULT_PREFS, carriesLocation, cleanPrefs, isLossy, optionsOf } from './exportprefs';

describe('export settings', () => {
  it('cleans what storage held', () => {
    expect(cleanPrefs(null)).toEqual(DEFAULT_PREFS);
    expect(cleanPrefs({ format: 'gif', avifSpeed: 40, webpQuality: 33.4, webpLossless: 'yes' })).toEqual({
      ...DEFAULT_PREFS,
      avifSpeed: 10,
      webpQuality: 33,
    });
  });

  it('sends only what applies to the format', () => {
    const p = { ...DEFAULT_PREFS, jpegQuality: 80, webpQuality: 70, avifQuality: 50, avifSpeed: 9 };
    expect(optionsOf({ ...p, format: 'tiff' })).toEqual({ format: 'tiff' });
    expect(optionsOf({ ...p, format: 'jpeg' })).toEqual({ format: 'jpeg', quality: 80 });
    expect(optionsOf({ ...p, format: 'webp' })).toEqual({ format: 'webp', quality: 70 });
    expect(optionsOf({ ...p, format: 'webp', webpLossless: true })).toEqual({ format: 'webp', lossless: true });
    expect(optionsOf({ ...p, format: 'avif' })).toEqual({ format: 'avif', quality: 50, speed: 9 });
  });

  it('knows which settings lose detail', () => {
    expect(isLossy({ ...DEFAULT_PREFS, format: 'png' })).toBe(false);
    expect(isLossy({ ...DEFAULT_PREFS, format: 'webp', webpLossless: true })).toBe(false);
    expect(isLossy({ ...DEFAULT_PREFS, format: 'webp' })).toBe(true);
    expect(isLossy({ ...DEFAULT_PREFS, format: 'avif' })).toBe(true);
  });
});

describe('project exports', () => {
  it('send no encoder settings, and are remembered', () => {
    const p = { ...DEFAULT_PREFS, kind: 'project' as const, format: 'jpeg' as const, jpegQuality: 50 };
    expect(optionsOf(p)).toEqual({ format: 'jpeg', project: true });
    expect(isLossy(p)).toBe(false);
    expect(cleanPrefs({ kind: 'project' }).kind).toBe('project');
    expect(cleanPrefs({ kind: 'zip' }).kind).toBe('picture');
  });
});

describe('location (D-109)', () => {
  it('is off by default and sent only where it can go', () => {
    expect(DEFAULT_PREFS.location).toBe(false);
    expect(cleanPrefs({ location: 'yes' }).location).toBe(false);
    expect(cleanPrefs({ location: true }).location).toBe(true);
    const on = { ...DEFAULT_PREFS, location: true };
    expect(optionsOf({ ...on, format: 'jpeg' })).toEqual({ format: 'jpeg', quality: 95, location: true });
    expect(optionsOf({ ...on, format: 'png' })).toEqual({ format: 'png', location: true });
    expect(optionsOf({ ...on, format: 'tiff' })).toEqual({ format: 'tiff', location: true });
    expect(optionsOf({ ...on, format: 'dng' })).toEqual({ format: 'dng', location: true });
    expect(optionsOf({ ...on, kind: 'project' })).toEqual({ format: 'tiff', project: true, location: true });
    // WebP and AVIF carry no metadata: nothing sent, the switch greyed.
    expect(optionsOf({ ...on, format: 'webp' })).toEqual({ format: 'webp', quality: 90 });
    expect(optionsOf({ ...on, format: 'avif' })).toEqual({ format: 'avif', quality: 80, speed: 6 });
    expect(carriesLocation({ ...on, format: 'avif' })).toBe(false);
    expect(carriesLocation({ ...on, kind: 'project', format: 'avif' })).toBe(true);
  });
});
