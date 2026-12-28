// RX-UI: steps' names, the same in photoRx.
// Step names: the effect's name, numbered when the stack holds more than
// one of it (echo-0, echo-1, ...). A step keeps its number for life, so it
// stays "echo-1" when moved; a new step takes the next number after the
// highest in use, and numbers start again at 0 once none are left. Steps kept
// inside a smush count too (the callers give them first), or Unsmush would
// bring back a second echo-0.
// A text is called by its words, and a shape by its kind, without a number.

import { thingName } from 'rx-ui/layers';
import type { StepState } from './types';

/**
 * Give numbers to steps that have none, and to the later of two with the same
 * one (edits saved before a smush's steps were counted). Returns the same
 * array when nothing changed.
 */
export function numberSteps<T extends StepState>(steps: T[]): T[] {
  const taken = new Set<string>();
  steps = clean(steps, (s) => {
    const key = `${s.effect}-${s.n}`;
    if (s.n === undefined || !taken.has(key)) return taken.add(key), s;
    const { n: _twin, ...rest } = s;
    return rest as T;
  });
  if (steps.every((s) => s.n !== undefined)) return steps;
  const next = new Map<string, number>();
  for (const s of steps) {
    if (s.n !== undefined) next.set(s.effect, Math.max(next.get(s.effect) ?? 0, s.n + 1));
  }
  return steps.map((s) => {
    if (s.n !== undefined) return s;
    const n = next.get(s.effect) ?? 0;
    next.set(s.effect, n + 1);
    return { ...s, n };
  });
}

/** As `map`, but the same array when no item changed. */
function clean<T>(list: T[], f: (t: T) => T): T[] {
  const out = list.map(f);
  return out.some((t, i) => t !== list[i]) ? out : list;
}

/** The number shown after the effect's name: only when it is there more than once. */
export function stepNumber(step: StepState, steps: StepState[]): string {
  if (thingName(step)) return '';
  const twins = steps.reduce((k, s) => k + (s.effect === step.effect ? 1 : 0), 0);
  return twins > 1 ? String(step.n ?? '') : '';
}

/** The effect's label: echo, or echo-0, echo-1, ... */
export function effectLabel(step: StepState, steps: StepState[]): string {
  const own = thingName(step);
  if (own) return own;
  const n = stepNumber(step, steps);
  return n ? `${step.effect}-${n}` : step.effect;
}

/** How a step is labelled in the stack: its own name (D-82), or the effect's label. */
export function stepName(step: StepState, steps: StepState[]): string {
  return step.name ?? effectLabel(step, steps);
}
