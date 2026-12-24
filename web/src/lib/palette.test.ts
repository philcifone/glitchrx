import { describe, expect, it } from 'vitest';
import { groupEffects, paramShown, stepUsesSamples, usesSamples } from './palette';
import type { EffectGroup, EffectInfo } from './types';

const GROUP: Record<string, EffectGroup> = {
  invert: 'data',
  bitcrush: 'data',
  backwards: 'data',
  shift: 'data',
  shuffle: 'data',
  pixelsort: 'pixel',
};

const fx = (id: string): EffectInfo => ({
  id,
  group: GROUP[id] ?? 'audio',
  version: 1,
  audacity: '',
  summary: '',
  details: '',
  random_within: false,
  exact_preview: false,
  params: [],
});

describe('groupEffects', () => {
  it('splits the groups, in picker order', () => {
    const ids = ['shuffle', 'pixelsort', 'echo', 'stutter', 'reverb', 'shift', 'delay', 'amplify', 'bitcrush', 'backwards', 'speed', 'phaser'];
    const groups = groupEffects(ids.map(fx));
    expect(groups.map((g) => [g.label, g.effects.map((e) => e.id)])).toEqual([
      ['Delay', ['echo', 'delay', 'reverb']],
      ['Distortion', ['amplify', 'bitcrush']],
      ['Modulation', ['phaser']],
      ['Tempo', ['speed']],
      ['Data', ['backwards', 'shift', 'shuffle']],
      ['Pixel', ['pixelsort', 'stutter']],
    ]);
  });

  it('shows stutter with the pixel effects and invert with the adjustments, for display only', () => {
    const groups = groupEffects([fx('invert'), fx('stutter')]);
    expect(groups.map((g) => g.id)).toEqual(['pixel', 'adjust']);
    // They still read samples.
    expect(usesSamples(fx('stutter'))).toBe(true);
    expect(stepUsesSamples(fx('invert'), {})).toBe(true);
  });

  it('splits the filters along the Audacity menu, the Photo group last', () => {
    const ids = ['invert', 'eq', 'lowpass', 'pitch', 'freeze', 'basstreble', 'denoise', 'pluck'];
    const groups = groupEffects(ids.map((id) => ({ ...fx(id), group: id === 'invert' ? 'data' : 'filter' })));
    expect(groups.map((g) => [g.label, g.effects.map((e) => e.id)])).toEqual([
      ['Delay', ['pluck']],
      ['Tempo', ['pitch']],
      ['EQ', ['basstreble', 'eq']],
      ['Filters', ['lowpass']],
      ['Spectral', ['denoise', 'freeze']],
      ['Photo', ['invert']],
    ]);
  });

  it('puts unknown effects last in their group and drops empty groups', () => {
    const groups = groupEffects([fx('wobble'), fx('echo')]);
    expect(groups).toHaveLength(1);
    expect(groups[0].effects.map((e) => e.id)).toEqual(['echo', 'wobble']);
  });

  it('keeps collage out of the picker until it has its controls', () => {
    expect(groupEffects([fx('collage'), fx('echo')]).flatMap((g) => g.effects.map((e) => e.id))).toEqual(['echo']);
  });

  it('knows pixel effects ignore the sample settings', () => {
    expect(usesSamples(fx('pixelsort'))).toBe(false);
    expect(usesSamples(fx('echo'))).toBe(true);
  });
});

describe('invert modes (D-84)', () => {
  const invert: EffectInfo = {
    ...fx('invert'),
    params: [{ name: 'mode', kind: 'choice', default: 'samples', help: '', choices: ['samples', 'hue', 'solarize'] }],
  } as EffectInfo;

  it('uses the encoding only in samples mode, the default', () => {
    expect(stepUsesSamples(invert, {})).toBe(true);
    expect(stepUsesSamples(invert, { mode: 'samples' })).toBe(true);
    expect(stepUsesSamples(invert, { mode: 'hue' })).toBe(false);
    expect(stepUsesSamples(fx('echo'), { mode: 'hue' })).toBe(true);
    expect(stepUsesSamples(fx('pixelsort'), {})).toBe(false);
  });

  it('shows channel and threshold only where they apply', () => {
    expect(paramShown(invert, 'channel', {})).toBe(false);
    expect(paramShown(invert, 'channel', { mode: 'solarize' })).toBe(true);
    expect(paramShown(invert, 'threshold', { mode: 'solarize' })).toBe(true);
    expect(paramShown(invert, 'threshold', { mode: 'hue' })).toBe(false);
    expect(paramShown(invert, 'mode', { mode: 'hue' })).toBe(true);
  });
});
