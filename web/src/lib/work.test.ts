// Copied from photoRx 0.18.0's lib/work.test.ts, unchanged.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DELAY_MS, HOLD_MS, Signal } from './work.svelte';

describe('the working signal', () => {
  let t = 0;
  beforeEach(() => {
    vi.useFakeTimers();
    t = 0;
  });
  afterEach(() => vi.useRealTimers());
  const advance = (ms: number) => {
    t += ms;
    vi.advanceTimersByTime(ms);
  };

  it('stays hidden for quick work', () => {
    const s = new Signal(() => t);
    const end = s.begin();
    advance(DELAY_MS - 10);
    end();
    advance(1000);
    expect(s.shown).toBe(false);
  });

  it('shows after the delay and holds at least the minimum', () => {
    const s = new Signal(() => t);
    const end = s.begin();
    advance(DELAY_MS);
    expect(s.shown).toBe(true);
    advance(50);
    end();
    advance(HOLD_MS - 60);
    expect(s.shown).toBe(true);
    advance(20);
    expect(s.shown).toBe(false);
  });

  it('shows at once for work that holds up the page', () => {
    const s = new Signal(() => t);
    const quick = s.begin();
    const end = s.begin(true);
    expect(s.shown).toBe(true);
    end();
    quick();
    advance(HOLD_MS - 10);
    expect(s.shown).toBe(true);
    advance(20);
    expect(s.shown).toBe(false);
  });

  it('shows while any of several overlapping works runs', () => {
    const s = new Signal(() => t);
    const a = s.begin();
    const b = s.begin();
    advance(DELAY_MS + HOLD_MS);
    a();
    advance(HOLD_MS);
    expect(s.shown).toBe(true);
    b();
    b(); // ending twice counts once
    advance(1);
    expect(s.shown).toBe(false);
  });
});
