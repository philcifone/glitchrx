import { describe, expect, it } from 'vitest';
import { axis, foldLog, format, hex, level, logLine, wave, type Heard } from './machine';

const side = { bytes: [], samples: [] };
const heard: Heard = {
  pixels: false, encoding: 's16le', channels: 1, layout: 'normal', width: 2, window: 1, windows: 1,
  stream: 72_000_000, at: 0, changed: true, before: side, after: side,
  trace: { step: 1, before: [], after: [] },
};

describe('the signal', () => {
  it('counts samples, not bytes', () => {
    expect(format(heard)).toBe('s16le, mono, 36,000,000 samples');
    expect(format({ ...heard, channels: 3, layout: 'bmp' })).toBe('s16le, RGB, bmp layout, 36,000,000 samples');
    expect(format({ ...heard, pixels: true })).toBe('pixels, 24,000,000 of them');
  });
  it('groups the bytes by sample, whole ones only', () => {
    expect(hex([0, 255, 16, 1, 9], 2)).toEqual(['00 ff', '10 01']);
  });
  it('lines the samples up', () => {
    expect([0.5, -0.03125, 0].map(level)).toEqual(['+0.5000', '-0.0313', '+0.0000']);
  });
  it('draws the first channel, loud up', () => {
    expect(wave([0.5, 9, -0.5, 9], 2)).toBe('M0 -0.5L100 0.5');
    expect(wave([], 1)).toBe('');
  });
});

describe('the axis', () => {
  it('fits a quiet wave', () => {
    const a = axis([-0.55, -0.45]);
    expect(a.lo).toBeCloseTo(-0.56);
    expect(a.hi).toBeCloseTo(-0.44);
  });
  it('stays while the wave still fills it, and only then', () => {
    const a = axis([-0.5, 0.5]);
    expect(axis([-0.4, 0.3], a)).toBe(a);
    expect(axis([-0.4, 0.9], a)).not.toBe(a);
    expect(axis([0, 0.1], a)).not.toBe(a);
  });
  it('is never closer than a few steps of 8 bits', () => {
    const a = axis([0.2, 0.2]);
    expect(a.hi - a.lo).toBeCloseTo(0.1);
  });
});

describe('logLine', () => {
  it('splits a line', () => {
    const l = logLine('2026-12-23T17:20:16.796395Z  WARN could not read "a.jpg"');
    expect(l.level).toBe('warn');
    expect(l.text).toBe('could not read "a.jpg"');
    expect(l.time).toMatch(/^\d\d:20:16$/);
  });
  it('shows what it cannot split as it is', () => {
    expect(logLine('and more')).toEqual({ time: '', level: 'info', text: 'and more' });
  });
});

describe('foldLog', () => {
  const at = (time: string, text: string, level: 'info' | 'warn' = 'info') => ({ time, level, text });
  const render = (what: string, ms: number) => `rendered what="${what}" size=9x9 jams=5 cached=2 ms=${ms}`;

  it('folds a drag, at its last time, and keeps one alone as it was', () => {
    const got = foldLog([at('1', render('preview', 21)), at('2', render('preview', 10)), at('3', render('preview', 12)), at('4', render('full', 466))]);
    expect(got).toEqual([at('3', 'rendered preview x3, 10-21 ms'), at('4', render('full', 466))]);
  });
  it('folds only what is side by side, and never a warning into a render', () => {
    const got = foldLog([at('1', render('full', 5)), at('2', 'no thumbnail', 'warn'), at('3', render('full', 5)), at('4', render('full', 5))]);
    expect(got.map((l) => l.text)).toEqual([render('full', 5), 'no thumbnail', 'rendered full x2, 5 ms']);
  });
  it('counts the same line said again', () => {
    expect(foldLog([at('1', 'gone', 'warn'), at('2', 'gone', 'warn')])).toEqual([at('2', 'gone x2', 'warn')]);
  });
});
