import { describe, expect, it } from 'vitest';
import { inSight } from './closegap';

const pane = { top: 100, bottom: 700 };

describe('the part of a deleted card that is animated', () => {
  it('a card wholly in sight is all of it', () => {
    expect(inSight({ top: 200, bottom: 500 }, pane)).toEqual({ height: 300, over: 0, cut: 0 });
  });

  it('a card scrolled part way out starts at the top of the pane', () => {
    expect(inSight({ top: -300, bottom: 500 }, pane)).toEqual({ height: 392, over: 8, cut: 400 });
  });

  it('a card longer than the pane ends just past its foot', () => {
    expect(inSight({ top: 200, bottom: 2000 }, pane)).toEqual({ height: 516, over: 0, cut: 0 });
  });

  it('a card out of sight is not animated', () => {
    expect(inSight({ top: -300, bottom: 90 }, pane)).toBeNull();
    expect(inSight({ top: 700, bottom: 900 }, pane)).toBeNull();
  });
});
