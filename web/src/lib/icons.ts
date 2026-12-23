// RX-UI: the tools' icons, a near copy of photoRx's.
// An icon for each effect, for the effect palette and step headers.
//
// Picked by Phil from a contact sheet of Lucide icons: playful rather than
// literal (a mountain for echo, a drum for stutter). The dice stays
// reserved for re-rolling seeds, and shuffle for shaking settings. Distort
// is a shell (Phil, 2026-11-22), for its spiralling warp.

import Mountain from '@lucide/svelte/icons/mountain';
import MicVocal from '@lucide/svelte/icons/mic-vocal';
import Copy from '@lucide/svelte/icons/copy';
import IterationCw from '@lucide/svelte/icons/iteration-cw';
import Megaphone from '@lucide/svelte/icons/megaphone';
import Eclipse from '@lucide/svelte/icons/eclipse';
import Blocks from '@lucide/svelte/icons/blocks';
import Rewind from '@lucide/svelte/icons/rewind';
import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
import Orbit from '@lucide/svelte/icons/orbit';
import Drum from '@lucide/svelte/icons/drum';
import Tornado from '@lucide/svelte/icons/tornado';
import Footprints from '@lucide/svelte/icons/footprints';
import Shell from '@lucide/svelte/icons/shell';
import Rabbit from '@lucide/svelte/icons/rabbit';
import ArrowDownWideNarrow from '@lucide/svelte/icons/arrow-down-wide-narrow';
import HandGrab from '@lucide/svelte/icons/hand-grab';
import Sparkles from '@lucide/svelte/icons/sparkles';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import Palette from '@lucide/svelte/icons/palette';
import SunMoon from '@lucide/svelte/icons/sun-moon';
import Waves from '@lucide/svelte/icons/waves';
import ChartSpline from '@lucide/svelte/icons/chart-spline';
import KeyboardMusic from '@lucide/svelte/icons/keyboard-music';
import CloudFog from '@lucide/svelte/icons/cloud-fog';
import Metronome from '@lucide/svelte/icons/metronome';
import TrendingUp from '@lucide/svelte/icons/trending-up';
import BrushCleaning from '@lucide/svelte/icons/brush-cleaning';
import RadioTower from '@lucide/svelte/icons/radio-tower';
import Magnet from '@lucide/svelte/icons/magnet';
import Ghost from '@lucide/svelte/icons/ghost';
import Snowflake from '@lucide/svelte/icons/snowflake';
import BetweenHorizontalStart from '@lucide/svelte/icons/between-horizontal-start';
import Guitar from '@lucide/svelte/icons/guitar';
import Activity from '@lucide/svelte/icons/activity';
import AudioWaveform from '@lucide/svelte/icons/audio-waveform';
import Funnel from '@lucide/svelte/icons/funnel';
import SlidersVertical from '@lucide/svelte/icons/sliders-vertical';
import AudioLines from '@lucide/svelte/icons/audio-lines';
import Binary from '@lucide/svelte/icons/binary';
import Blend from '@lucide/svelte/icons/blend';
import Grid3x3 from '@lucide/svelte/icons/grid-3x3';
import Aperture from '@lucide/svelte/icons/aperture';
import ChartBellCurve from '@lucide/svelte/icons/chart-bell-curve';
import CurvesIcon from '../components/CurvesIcon.svelte';
import Vibrate from '@lucide/svelte/icons/vibrate';
import Radio from '@lucide/svelte/icons/radio';
import Wind from '@lucide/svelte/icons/wind';
import Users from '@lucide/svelte/icons/users';
import TvMinimal from '@lucide/svelte/icons/tv-minimal';
import BellRing from '@lucide/svelte/icons/bell-ring';
import ChevronsDownUp from '@lucide/svelte/icons/chevrons-down-up';
import ArrowUpToLine from '@lucide/svelte/icons/arrow-up-to-line';

export type IconComponent = typeof Mountain;

const ICONS: Record<string, IconComponent> = {
  echo: Mountain,
  delay: Copy,
  reverb: IterationCw,
  amplify: Megaphone,
  invert: Eclipse,
  bitcrush: Blocks,
  backwards: Rewind,
  shift: MoveHorizontal,
  shuffle: Orbit,
  stutter: Drum,
  // Second batch (2d): a swirl for the phaser, a foot pedal for the wah,
  // a spark for distortion, a rabbit for speed.
  phaser: Tornado,
  wahwah: Footprints,
  distort: Shell,
  // 0.10.0, provisional: squeezed together for the compressor, a ceiling
  // for the limiter.
  compressor: ChevronsDownUp,
  limiter: ArrowUpToLine,
  speed: Rabbit,
  // Phase 3: the sort glyph, wide to narrow, as pixels settle by brightness.
  pixelsort: ArrowDownWideNarrow,
  pull: HandGrab,
  // Phase 5c adjustments: more literal, as photo tools are: a histogram for
  // levels, an S curve for curves, a palette for hue and saturation, and sun
  // and moon for tinting highlights and shadows.
  levels: ChartColumn,
  // A photo editor's S curve on chart axes (Phil, 2026-11-28).
  curves: CurvesIcon as IconComponent,
  hsl: Palette,
  balance: SunMoon,
  // The filters (D-71), provisional until Phil picks: soft waves for
  // low-pass, a spiky trace for high-pass, one waveform picked out for
  // band-pass, a funnel for the notch, and an EQ's sliders.
  lowpass: Waves,
  highpass: Activity,
  bandpass: AudioWaveform,
  notch: Funnel,
  basstreble: SlidersVertical,
  // 0.5.0, provisional until Phil picks: a curve drawn on a chart (Phil
  // kept it, 2026-12-02), a keyboard for pitch, fog for Paulstretch's washes.
  eq: ChartSpline,
  pitch: KeyboardMusic,
  paulstretch: CloudFog,
  // Folded in from 0.5.1, provisional: a metronome for tempo, a rising
  // line for the sliding stretch, a cleaning brush for noise reduction.
  tempo: Metronome,
  slide: TrendingUp,
  denoise: BrushCleaning,
  // 0.5.1's original effects, provisional: a transmitter for the
  // frequency shifter (a radio's sideband), a magnet for the drag toward
  // the light.
  freqshift: RadioTower,
  drag: Magnet,
  // A snowflake for the freeze, rows slotting in for the cross-synthesis,
  // a guitar for the plucked string.
  freeze: Snowflake,
  crossrow: BetweenHorizontalStart,
  vocoder: MicVocal, // provisional (0.10.0)
  pluck: Guitar,
  // 0.4.0, provisional until Phil picks: a buzzing phone for tremolo, a
  // radio's carrier for ring modulation, wind for the flanger's whoosh,
  // voices for the chorus, a television's static for noise, a bell for tone.
  tremolo: Vibrate,
  ringmod: Radio,
  flanger: Wind,
  chorus: Users,
  noise: TvMinimal,
  tone: BellRing,
};

/** The effect's icon; effects added later fall back to sparkles. */
export const iconFor = (effect: string): IconComponent => ICONS[effect] ?? Sparkles;

// Each effect group's icon, for the add tab's first column (D-86), picked
// by Phil from three candidates each (2026-11-27): sound for audio, ones
// and zeros for data, two overlapping circles for filters (what passes
// where they meet), a grid for pixels, and the contrast disc for adjust
// (the Photo group). 0.5.0's groups (Phil, 2026-12-03): a drawn curve for
// EQ, a metronome for Tempo, a ghost for Spectral; the sound lines carried
// over to Delay (Audio's, before), and distort's own shell for Distortion
// (Phil, 2026-12-04).
const GROUP_ICONS: Record<string, IconComponent> = {
  audio: AudioLines,
  distortion: Shell,
  modulation: ChartBellCurve,
  data: Binary,
  eq: ChartSpline,
  filter: Blend,
  tempo: Metronome,
  spectral: Ghost,
  pixel: Grid3x3,
  adjust: Aperture,
};

/** The effect group's icon; groups added later fall back to sparkles. */
export const groupIconFor = (group: string): IconComponent => GROUP_ICONS[group] ?? Sparkles;

/**
 * The paths of Lucide icons that the app also shows struck through
 * (Slashed.svelte), copied from Lucide 24 x 24 (ISC license). Lucide has no
 * apple-off or venetian-mask-off.
 */
export const OFF_PATHS = {
  /** The mask overlay (rubylith), hidden. */
  apple: ['M12 6.528V3a1 1 0 0 1 1-1h0', 'M18.237 21A15 15 0 0 0 22 11a6 6 0 0 0-10-4.472A6 6 0 0 0 2 11a15.1 15.1 0 0 0 3.763 10 3 3 0 0 0 3.648.648 5.5 5.5 0 0 1 5.178 0A3 3 0 0 0 18.237 21'],
  /** A mask, or one of its components, switched off. */
  venetianMask: [
    'M18 11c-1.5 0-2.5.5-3 2',
    'M4 6a2 2 0 0 0-2 2v4a5 5 0 0 0 5 5 8 8 0 0 1 5 2 8 8 0 0 1 5-2 5 5 0 0 0 5-5V8a2 2 0 0 0-2-2h-3a8 8 0 0 0-5 2 8 8 0 0 0-5-2z',
    'M6 11c1.5 0 2.5.5 3 2',
  ],
} as const;
