// How the effect picker groups effects.
//
// The server says which group each effect is in, which also decides how
// it reads the picture (samples, or whole pixels). The picker's groups
// mostly follow it, but not always (Phil, 2026-11-28): a few effects sit
// where they look at home, without changing how they work (`SHELF`), and
// Modulation exists only here, to keep Audio from overflowing. "Audio" effects behave
// like their Audacity namesakes: they listen to the samples and add to them
// (repeats, ghosts, gain). "Data" effects treat the bytes as data: flipping,
// crushing, reversing, moving them around. "Pixel" effects are not audio at
// all: they work on whole pixels in two dimensions (pixel sorting).
// "Photo" (the server's "adjust") holds the photo tools (levels, curves,
// hue and saturation, color balance), steps like any other. Within a
// group, effects keep a fixed picker order, so related ones sit together.
//
// 0.5.0's effects split Filters up, mostly along Audacity's own menu
// (Phil, 2026-12-03): EQ, Filters, Tempo (Audacity's "Pitch and Tempo")
// and Spectral exist only here; on the server those effects are all
// "filter", which reads samples as the Audio ones do.

import type { EffectGroup, EffectInfo } from './types';

/** A group in the picker: the server's groups, and the picker's own. */
export type Shelf = EffectGroup | 'modulation' | 'eq' | 'tempo' | 'spectral';

export interface Group {
  id: Shelf;
  label: string;
  /** What the group holds, in a line (the desktop rail's tooltip). */
  about: string;
  effects: EffectInfo[];
}

const GROUPS: { id: Shelf; label: string; about: string }[] = [
  { id: 'audio', label: 'Audio', about: 'Like their Audacity namesakes: repeats, ghosts, gain, distortion' },
  { id: 'modulation', label: 'Modulation', about: 'Swept by a wave: phaser, wah, tremolo, ring modulation, flanger, chorus' },
  { id: 'data', label: 'Data', about: 'The bytes as data: crushed, reversed, moved around, or made anew' },
  { id: 'eq', label: 'EQ', about: 'Boost or cut detail by its size: bass and treble, or a curve you draw' },
  { id: 'filter', label: 'Filters', about: 'Keep or remove detail by its size: low, high, band and notch' },
  { id: 'tempo', label: 'Tempo', about: 'Detail moved in time: faster, slower, higher, lower, stretched' },
  { id: 'spectral', label: 'Spectral', about: 'Taken apart into frequencies and rebuilt: gated, shifted, frozen, crossed' },
  { id: 'pixel', label: 'Pixel', about: 'Whole pixels and whole rows, in two dimensions' },
  { id: 'adjust', label: 'Photo', about: 'Photo tools: levels, curves, hue and saturation, color balance, invert' },
];

/**
 * Effects shown in another group than the server's (Phil, 2026-11-28).
 * Display only: stutter still repeats samples and invert still reads them
 * in its default mode, whatever group they appear in.
 */
const SHELF: Record<string, Shelf> = {
  phaser: 'modulation',
  wahwah: 'modulation',
  tremolo: 'modulation',
  ringmod: 'modulation',
  flanger: 'modulation',
  chorus: 'modulation',
  stutter: 'pixel',
  invert: 'adjust',
  // 0.5.0 and the originals (Phil, 2026-12-03).
  basstreble: 'eq',
  eq: 'eq',
  speed: 'tempo',
  tempo: 'tempo',
  pitch: 'tempo',
  slide: 'tempo',
  paulstretch: 'tempo',
  denoise: 'spectral',
  loudest: 'spectral',
  freqshift: 'spectral',
  freeze: 'spectral',
  crossrow: 'spectral',
  // Delays with feedback, beside echo and delay.
  pluck: 'audio',
  drag: 'audio',
};

/** The picker group an effect appears in. */
export const shelfOf = (e: EffectInfo): Shelf => SHELF[e.id] ?? e.group ?? 'audio';

/** Picker order inside each group; effects not listed go last. */
const ORDER = [
  'echo', 'delay', 'reverb', 'pluck', 'drag', 'amplify', 'distort',
  'phaser', 'wahwah', 'tremolo', 'ringmod', 'flanger', 'chorus',
  'bitcrush', 'backwards', 'shift', 'shuffle', 'noise', 'tone',
  'basstreble', 'eq',
  'lowpass', 'highpass', 'bandpass', 'notch',
  'speed', 'tempo', 'pitch', 'slide', 'paulstretch',
  'denoise', 'loudest', 'freqshift', 'freeze', 'crossrow',
  'pixelsort', 'pull', 'stutter',
  'levels', 'curves', 'hsl', 'balance', 'invert',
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
    effects: effects.filter((e) => shelfOf(e) === g.id).sort((a, b) => rank(a.id) - rank(b.id)),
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
