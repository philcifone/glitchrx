import { describe, expect, it } from 'vitest';
import { DRAWINGS, drawn } from './waves';

describe('wave drawings', () => {
  it('draws every oscillator wave', () => {
    expect(drawn(['sine', 'triangle', 'saw', 'inverse-saw', 'square'])).toBe(true);
  });

  it('draws nothing unless every choice has a drawing', () => {
    expect(drawn(['sine', 'noise'])).toBe(false);
    expect(drawn([])).toBe(false);
  });

  it('keeps each drawing inside its box', () => {
    for (const d of Object.values(DRAWINGS)) {
      const numbers = d.match(/-?\d+(\.\d+)?/g)!.map(Number);
      expect(numbers.every((n) => n >= 0 && n <= 24)).toBe(true);
    }
  });
});
