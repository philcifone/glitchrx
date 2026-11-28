// How the effect picker groups effects.
//
// The server says which group each effect is in. "Audio" effects behave
// like their Audacity namesakes: they listen to the samples and add to them
// (repeats, ghosts, gain). "Data" effects treat the bytes as data: flipping,
// crushing, reversing, moving them around. "Pixel" effects are not audio at
// all: they work on whole pixels in two dimensions (pixel sorting).
// "Adjust" holds the photo tools (levels, curves, hue and saturation,
// color balance), steps like any other. Within a group, effects keep a
// fixed picker order, so related ones sit together.

import type { EffectGroup, EffectInfo } from './types';

export interface Group {
  id: EffectGroup;
  label: string;
  /** What the group holds, in a line (the desktop rail's tooltip). */
  about: string;
  effects: EffectInfo[];
}

const GROUPS: { id: EffectGroup; label: string; about: string }[] = [
  { id: 'audio', label: 'Audio', about: 'Like their Audacity namesakes: they listen to the samples and add to them' },
  { id: 'data', label: 'Data', about: 'The bytes as data: flipped, crushed, reversed, moved around' },
  { id: 'filter', label: 'Filters', about: 'Keep or remove detail by its size, as an equalizer does' },
  { id: 'pixel', label: 'Pixel', about: 'Whole pixels, in two dimensions' },
  { id: 'adjust', label: 'Adjust', about: 'Photo tools: levels, curves, hue and saturation, color balance' },
];

/** Picker order inside each group; effects not listed go last. */
const ORDER = [
  'echo', 'delay', 'reverb', 'phaser', 'wahwah', 'amplify', 'distort', 'speed', 'stutter',
  'invert', 'bitcrush', 'backwards', 'shift', 'shuffle',
  'lowpass', 'highpass', 'bandpass', 'notch', 'basstreble',
  'pixelsort',
  'levels', 'curves', 'hsl', 'balance',
];

/** The effects in picker order, by group; empty groups are left out. */
export function groupEffects(effects: EffectInfo[]): Group[] {
  const rank = (id: string) => {
    const i = ORDER.indexOf(id);
    return i < 0 ? ORDER.length : i;
  };
  return GROUPS.map((g) => ({
    id: g.id,
    label: g.label,
    about: g.about,
    effects: effects.filter((e) => (e.group ?? 'audio') === g.id).sort((a, b) => rank(a.id) - rank(b.id)),
  })).filter((g) => g.effects.length > 0);
}

/** Whether the step's encoding and channels can apply to this effect (in some mode). */
export function usesSamples(e: EffectInfo | undefined): boolean {
  return e?.group !== 'pixel' && e?.group !== 'adjust';
}

/**
 * Effects with modes that change which settings apply (D-84): invert's
 * color modes work on whole pixels, so the encoding does not apply, and
 * its channel and threshold only mean something in some modes. Mirrors
 * the effect's own `on_pixels` (crates/glitchrx-core/src/effects/invert.rs).
 */
const MODES: Record<string, { param: string; samples: string[]; only: Record<string, string[]> }> = {
  invert: {
    param: 'mode',
    samples: ['samples'],
    only: { channel: ['negative', 'linear', 'solarize'], threshold: ['solarize'] },
  },
};

/** The step's mode, or its default (undefined for effects without modes). */
function modeOf(e: EffectInfo, params: Record<string, string>): string | undefined {
  const m = MODES[e.id];
  if (!m) return undefined;
  return params[m.param] ?? e.params.find((p) => p.name === m.param)?.default;
}

/** Whether this step, in its current mode, uses the encoding and channels. */
export function stepUsesSamples(e: EffectInfo | undefined, params: Record<string, string>): boolean {
  if (!e || !usesSamples(e)) return false;
  const mode = modeOf(e, params);
  return mode === undefined || MODES[e.id].samples.includes(mode);
}

/** Whether a setting applies to this step in its current mode. */
export function paramShown(e: EffectInfo, name: string, params: Record<string, string>): boolean {
  const only = MODES[e.id]?.only[name];
  return !only || only.includes(modeOf(e, params) ?? '');
}

/**
 * Whether Shake suits the effect. Not for adjustments: random levels or
 * curves are rarely a happy accident, and black and white points drawn
 * independently can cross.
 */
export function shakes(e: EffectInfo | undefined): boolean {
  return e?.group !== 'adjust';
}
