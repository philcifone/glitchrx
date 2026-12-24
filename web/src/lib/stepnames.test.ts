import { describe, expect, it } from 'vitest';
import { numberSteps, stepName } from './stepnames';
import type { StepState } from './types';

const step = (uid: string, effect: string, n?: number): StepState => ({
  uid,
  effect,
  seed: '1',
  params: {},
  enabled: true,
  ...(n === undefined ? {} : { n }),
});

describe('step names', () => {
  it('numbers new steps after the highest in use, per effect', () => {
    const s = numberSteps([step('a', 'echo', 1), step('b', 'echo'), step('c', 'invert'), step('d', 'echo')]);
    expect(s.map((x) => x.n)).toEqual([1, 2, 0, 3]);
    const all = [s[0]];
    expect(numberSteps(all)).toBe(all);
  });

  it('gives the later of two twins the next number, the first keeping its', () => {
    const s = numberSteps([step('a', 'hsl', 0), step('b', 'curves', 0), step('c', 'hsl', 0), step('d', 'hsl', 1), step('e', 'hsl', 0)]);
    expect(s.map((x) => x.n)).toEqual([0, 0, 2, 1, 3]);
    expect(numberSteps(s)).toBe(s);
  });

  it('shows the number only when an effect is there more than once', () => {
    const s = [step('a', 'echo', 0), step('b', 'echo', 1), step('c', 'invert', 4)];
    expect(s.map((x) => stepName(x, s))).toEqual(['echo-0', 'echo-1', 'invert']);
  });
});
