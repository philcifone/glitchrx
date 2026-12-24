// Shapes shared with the server (see crates/glitchrx-serve/src/dto.rs).

export type ParamKind = 'int' | 'float' | 'size' | 'region' | 'choice' | 'set' | 'curve' | 'eq-curve' | 'picture' | 'sound';

export interface ParamInfo {
  name: string;
  kind: ParamKind;
  min?: number;
  max?: number;
  choices?: string[];
  default: string;
  help: string;
  /** Shared placement parameter (region, hits, len). */
  placement: boolean;
}

/** Picker section. Pixel effects work on whole pixels: no encoding or channels. */
export type EffectGroup = 'audio' | 'data' | 'filter' | 'pixel' | 'adjust';

/** What one value of a choice setting does; More info shows the one picked. */
export interface ChoiceNote {
  param: string;
  value: string;
  text: string;
}

export interface EffectInfo {
  id: string;
  group: EffectGroup;
  version: number;
  summary: string;
  details: string;
  /** What single values of a choice setting do (invert's modes, D-84). */
  notes?: ChoiceNote[];
  /** The Audacity effect this one follows. */
  audacity: string;
  /** Draws random numbers inside each window, so the seed matters even with hits=0. */
  random_within: boolean;
  /** A scaled preview cannot match the export; render exactly when idle. */
  exact_preview: boolean;
  /** Drawn by hand (pull): strokes instead of placement and seed (D-64). */
  strokes?: boolean;
  params: ParamInfo[];
  /** How steps from older versions become current (D-56), oldest first. */
  upgrades?: Upgrade[];
  /** Tabs that each keep their own values (Color balance, Hue and
   *  saturation, Curves, Levels); see lib/tabs.ts. */
  tabs?: Tabs;
}

/** How a step from an older version becomes current. */
export interface Upgrade {
  to: number;
  fill: Record<string, string>;
  /** The old choice (`tones`, `range`, `channel`) whose tab the values move into. */
  into_tabs?: { by: string; default: string };
}

/** An adjustment's tabs: the master's settings under their plain names,
 *  the others' as `TAB_NAME` (`shadows_red`, `reds_hue`, `red_points`). */
export interface Tabs {
  names: string[];
  master: string | null;
  params: string[];
  /** Several tabs selected at once, edited together (Hue and saturation's colors). */
  multi: boolean;
}

export interface DocInfo {
  id: string;
  name: string;
  /** Root-relative path when opened from the server; null for uploads. */
  path: string | null;
  /** Upright size in pixels. */
  width: number;
  height: number;
  /** A raw (`raf`, `cr2`, `dng`) is developed on the server, at 16 bits (D-98). */
  format: 'jpeg' | 'png' | 'tiff' | 'bmp' | 'raf' | 'cr2' | 'dng';
  /** EXIF orientation that was applied (1 = none). */
  orientation: number;
  has_icc: boolean;
  /** The color profile's name, if it has one. */
  profile: string | null;
  /** An AVIF export keeps these colors (no profile, sRGB or Display P3). */
  avif_keeps_profile: boolean;
  file_len: number;
  /** Raw RGB bytes the effects work on. */
  raw_len: number;
  /** Bits per channel in the file: 16 for a 16-bit TIFF or PNG or a raw (D-97). */
  depth: 8 | 16;
  /** Recipes on the server made on this photo, newest first. */
  recipes?: SavedRecipe[];
  /** Opened from a project (.glrx): its file name; `name` is the original's. */
  project?: string | null;
  /** The project's recipe, when one was just opened. */
  recipe?: RecipeDto;
}

/** A recipe file in the library or export folder on the server. */
export interface SavedRecipe {
  place: 'library' | 'export';
  /** Relative to that folder. */
  path: string;
  name: string;
  /** Seconds since 1970. */
  modified: number;
  /** The photo it was made on, when the recipe says. */
  source: string | null;
}

/** A sample encoding (Audacity's Import Raw Data choices). */
export interface EncodingInfo {
  id: string;
  /** Bytes per sample. */
  bytes: number;
  describe: string;
}

export interface ServerConfig {
  /** This page is the desktop app's own window: native Open, Save and
   *  folder dialogs (D-101). */
  desktop: boolean;
  /** The desktop app's window only: where its dialogs start, in full. */
  home?: string;
  pictures?: string;
  /** Saved presets are available on this server. */
  presets: boolean;
  /** The Settings sheet can choose library and export folders. */
  settings: boolean;
  version: string;
  /** The page build the server serves now (empty without one). */
  build?: string;
  browse: boolean;
  root_name: string | null;
  max_preview_side: number;
  encodings: EncodingInfo[];
}

/**
 * How many interleaved channels the samples form: mono, stereo, or three
 * (with 8-bit samples, one per color, so R, G and B are processed alone).
 */
export type Channels = 1 | 2 | 3;

/** How a mask operation combines with the mask so far. */
export type MaskMode = 'add' | 'subtract' | 'intersect';

/** One stroke of a brush component. */
export interface Stroke {
  /** Take back this brush's own paint instead of adding to it. */
  erase?: boolean;
  /** Diameter as a share of the picture's longer side. */
  size: number;
  hardness: number;
  /** Flat x, y list, as fractions of the picture. */
  points: number[];
}

/**
 * One mask component (see crates/glitchrx-core/src/mask.rs). Positions are
 * fractions of the picture (x of the width, y of the height); sizes are
 * fractions of its longer side.
 */
export type MaskOp = MaskCommon &
  (
    | { shape: 'brush'; stroke: Stroke[] }
    | { shape: 'linear'; from: [number, number]; to: [number, number] }
    /** A circle: centre `from`, edge through `to`. Hard-edged unless `hardness` < 1. */
    | { shape: 'radial'; from: [number, number]; to: [number, number]; hardness?: number }
    /** A rectangle: centre (fractions), size (shares of the longer side), clockwise turn in degrees. */
    | { shape: 'rect'; center: [number, number]; size: [number, number]; angle?: number }
    /** A closed pen outline: [x, y] corners and [x, y, hx, hy] smooth points (see lib/shapes.ts). */
    | { shape: 'path'; points: number[][]; loop?: boolean }
    /** `original`: read from the original photo, not the picture at the jam. */
    | { shape: 'brightness'; low: number; high: number; soft: number; original?: boolean }
    // 0.12.0's, which have no controls here yet: kept, drawn and turned.
    /** An ellipse, placed as a rectangle is. */
    | { shape: 'ellipse'; center: [number, number]; size: [number, number]; angle?: number }
    /** The pixels near a few colors picked from the photo. */
    | { shape: 'color'; color?: ColorPin[]; original?: boolean }
    /** One of the setlist's named masks, counted from 1. */
    | { shape: 'mask'; mask: number }
    /** A piece of the photo, counted from 1: its copies, its original, or both. */
    | { shape: 'piece'; piece: number; which?: 'copy' | 'original' | 'both' }
  );

/** What every mask component has besides its shape. */
export interface MaskCommon {
  mode: MaskMode;
  /** How strongly it counts, 0..1 (default 1). */
  opacity?: number;
  /** Blur of its edges, as a share of the longer side (default 0). */
  feather?: number;
  /** Its edges moved out, or in below 0 (default 0; 0.12.0). */
  grow?: number;
  /** How far around to look for the photo's own edges (default 0; 0.12.0). */
  refine?: number;
  /** Switched off: kept, but the mask is drawn without it (D-75). */
  off?: boolean;
}

export type MaskShape = MaskOp['shape'];

/** A color picked from the photo, with its spans of hue and light ([middle, half]). */
export interface ColorPin {
  rgb: [number, number, number];
  at: [number, number];
  hue: [number, number];
  light: [number, number];
}

/** A mask with a name, which any jam can use (`[[mask]]`, 0.12.0). */
export interface ListedMask {
  name: string;
  invert?: boolean;
  op?: MaskOp[];
}

/** A piece of the photo and its copies (`[[piece]]`, 0.12.0; see crates/glitchrx-core/src/collage.rs). */
export interface Piece {
  /** Its outline: a named mask, counted from 1. */
  mask: number;
  center: [number, number];
  copy?: { offset: [number, number]; scale?: number; angle?: number; flip?: boolean }[];
}

/** The tables jams and mask parts name by number. */
export interface Lists {
  masks?: ListedMask[];
  pieces?: Piece[];
}

/** Where a step's result shows. The server omits empty and default fields. */
export interface Mask {
  invert?: boolean;
  /** Switched off: kept, but the step shows everywhere (D-73). */
  off?: boolean;
  op?: MaskOp[];
}

/** A step as sent to the server. Seeds are strings: they are full u64s. */
export interface StepDto {
  effect: string;
  effect_version?: number;
  seed: string;
  /** The jam's own name (D-82); absent shows the effect's. */
  name?: string;
  /** Effect parameters, plus the step keys encoding, channels and opacity. */
  params: Record<string, string>;
  mask?: Mask;
  /** A pull step's strokes and pins, in the order made (D-64, D-68). */
  pull?: PullMark[];
  /** A collage jam's piece, counted from 1 (0.12.0). */
  piece?: number;
}

/** One thing drawn on a pull step: a stroke or a pin (it has `from`). */
export type PullMark = PullStroke | PullPin;

/**
 * One pull pin (see crates/glitchrx-core/src/pull.rs): the point at `from`
 * picked up and put down at `to`, as shares of the whole photo.
 */
export interface PullPin {
  /** Brush diameter, as a share of the photo's longer side. */
  size: number;
  from: [number, number];
  to: [number, number];
}

/** One pull stroke (see crates/glitchrx-core/src/pull.rs). */
export interface PullStroke {
  /** Brush diameter, as a share of the photo's longer side. */
  size: number;
  /** 0 to 1: how far the pixels at the centre follow the finger. */
  strength: number;
  /** Flat x, y list, as shares of the whole photo (like masks, D-52). */
  points: number[];
  /**
   * The brush it was drawn with (D-68): strokes of one brush share their
   * size and strength, and are resized together. Absent on strokes from
   * before brushes; each of those is a brush of its own.
   */
  brush?: number;
}

export interface RecipeDto extends Lists {
  /** Recipe-wide encoding and channels; a step may override them in its params. */
  encoding: string;
  channels: Channels;
  /** The order the jams read the bytes in (0.10.0; see lib/layout.ts): absent for normal. */
  layout?: string;
  /** The longest side of the canvas the steps run on (none: full size). */
  work_size?: number;
  /** Enlarge the result back to full size, with hard pixel edges. */
  scale_back?: boolean;
  /** The part of the photo kept, before anything else. */
  crop?: Crop;
  /** The crop frames the finished picture instead (D-69). */
  crop_result?: boolean;
  /** Which way up the photo is: its quarter turns (`[frame]`, 0.11.0). */
  frame?: Frame;
  /** The photo's file name, recorded in saved recipes. */
  source?: string;
  /**
   * Bits per channel the jams run at: 16, or absent for 8 (D-97). The GUI
   * sends the photo's own; a loaded setlist's is not kept.
   */
  depth?: 16;
  /** How a raw is developed (D-98): absent for as shot. Kept from a loaded setlist or project; no controls. */
  develop?: Develop;
  /**
   * The setlist's pictures (0.10.0): fingerprint to file name. Jams name a
   * picture by its fingerprint; the server holds the pixels.
   */
  pictures?: Record<string, string>;
  /** The setlist's sounds (0.10.0): fingerprint to file name, as pictures. */
  sounds?: Record<string, string>;
  /** Groups of jams (0.10.0); a step names its own with `group`, from 1. */
  groups?: GroupDto[];
  /** The jams at the top pressed into one picture (0.10.0); `steps` are the ones below it. */
  smush?: SmushDto;
  steps: WireStep[];
}

/**
 * A smush (0.10.0): its picture by fingerprint (the server holds it), how
 * many jams went into it, and the ones kept to unsmush (none: one-way).
 * Kept jams number their groups with the jams below, from the top.
 */
export interface SmushDto {
  picture: string;
  count: number;
  jams?: WireStep[];
}

/** A picture the server holds, as `/api/pictures` describes it. */
export interface PictureInfo {
  /** Its fingerprint (`blake3:...`). */
  id: string;
  name: string;
  width: number;
  height: number;
  /** The file's size in bytes. */
  size: number;
}

/** A sound the server holds, as `/api/sounds` describes it (0.10.0). */
export interface SoundInfo {
  /** Its fingerprint (`blake3:...`), taken from its decoded samples. */
  id: string;
  name: string;
  /** Its length in seconds. */
  seconds: number;
  /** Samples per second. */
  rate: number;
  /** What it adds to a project, in bytes. */
  size: number;
  /** The loudest sample in each of 200 stretches, 0 to 32767: its waveform. */
  peaks: number[];
}

/**
 * A raw's development settings, rx-raw's `[develop]` table (D-98), as
 * photoRx sets them: white balance (absent for the camera's own),
 * exposure in stops, the other sliders -100 to 100 (noise, color noise
 * and sharpen 0 to 100), a tone curve as the Curves step's points text,
 * and the version of the developing (2 since photoRx 0.10.0; a version 1
 * table is upgraded by `cleanDevelop`). glitchRx has no controls for
 * them: it keeps and names what a setlist brought.
 */
export interface Develop {
  version?: number;
  temperature?: number;
  tint?: number;
  exposure?: number;
  highlights?: number;
  shadows?: number;
  whites?: number;
  blacks?: number;
  curve?: string;
  rebuild_highlights?: boolean;
  noise?: number;
  color_noise?: number;
  dehaze?: number;
  vibrance?: number;
  saturation?: number;
  sharpen?: number;
}

/** A crop: shares (0 to 1) of the photo's width and height. */
/** The setlist's `[frame]`: quarter turns clockwise, 1 to 3 (a level frame is left out). */
export interface Frame {
  turns?: number;
}

export interface Crop {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A step in the editor: the DTO plus UI-only fields. */
export interface StepState extends StepDto {
  /** Stable key for Svelte's keyed each-blocks. */
  uid: string;
  /** Disabled steps stay in the stack but are left out of the render. */
  enabled: boolean;
  /** The group this step is in: a preset's or the user's own (see groups.ts). */
  group?: string;
  /** Its number among steps of the same effect (echo-0, echo-1; see stepnames.ts). */
  n?: number;
}

/**
 * Steps added from a preset, kept together under its name. `base` is the
 * preset's steps as added, written for its own `encoding` and `channels`.
 */
export interface PresetGroup {
  id: string;
  preset: string;
  encoding: string;
  channels: Channels;
  /** Absent for normal. */
  layout?: string;
  base: StepDto[];
}

/**
 * A group of jams the user made (0.10.0): jams kept together under a
 * name, switched off and on as one, and blended as one over the picture
 * they get. Unlike a preset group, it is part of the setlist and saved.
 */
export interface JamGroup {
  id: string;
  /** Always set in the app (a new group gets "Group 1" and so on). */
  name: string;
  /** Switched off: its jams are left out of the render, as a jam's switch does. */
  off?: boolean;
  /** 0..1; absent for 1. */
  opacity?: number;
  mask?: Mask;
}

/** Either kind of group a step can be in: one per step, one level only. */
export type AnyGroup = PresetGroup | JamGroup;

/** A group in the setlist as sent and saved (`[[group]]`). */
export interface GroupDto {
  name?: string;
  opacity?: number;
  mask?: Mask;
}

/** A step as sent and saved: in a group, its place in `groups`, from 1. */
export interface WireStep extends StepDto {
  group?: number;
}

export interface RecipeState extends Lists {
  encoding: string;
  channels: Channels;
  /** See RecipeDto. */
  layout?: string;
  /** See RecipeDto. */
  work_size?: number;
  scale_back?: boolean;
  crop?: Crop;
  crop_result?: boolean;
  /** See RecipeDto. Belongs to the photo, as a crop does. */
  frame?: Frame;
  /** See RecipeDto. Belongs to the photo it came with, as a crop does. */
  develop?: Develop;
  /** See RecipeDto. The Pictures card's; undo covers adding and removing. */
  pictures?: Record<string, string>;
  /** See RecipeDto. */
  sounds?: Record<string, string>;
  steps: StepState[];
  /**
   * Groups: preset groups (UI only, never sent to the server or saved in
   * recipes) and the user's own (saved, see JamGroup).
   */
  groups?: AnyGroup[];
  /** The jams at the top, smushed into one picture (see SmushState). */
  smush?: SmushState;
}

/**
 * A smush as the app holds it (0.10.0): the picture's fingerprint, how
 * many jams it holds, its PNG's size once known (what it adds to a
 * project), and the jams kept to unsmush, which never run while smushed
 * (none for a one-way smush, one reopened from a project saved without
 * them).
 */
export interface SmushState {
  picture: string;
  count: number;
  bytes?: number;
  jams: StepState[];
  /**
   * false: a saved project leaves the jams out (one-way once reopened).
   * The open page keeps them either way.
   */
  keep?: boolean;
}

/** A saved preset, as listed. */
export interface PresetInfo {
  name: string;
  steps: number;
  effects: string[];
  /** Seconds since 1970. */
  modified: number;
  /** Why this build cannot use it (an effect version that moved on, say). */
  error?: string;
}

export interface BrowseEntry {
  name: string;
  path: string;
  size: number;
  /** The file's modification time (ms), for its thumbnail's address. */
  v?: number;
}

export interface Listing {
  path: string;
  parent: string | null;
  dirs: BrowseEntry[];
  files: BrowseEntry[];
}

export type ExportFormat = 'tiff' | 'png' | 'jpeg' | 'webp' | 'avif' | 'dng' | 'bmp';

/** An export's format and, for the lossy ones, how to encode it. */
export interface ExportOptions {
  format: ExportFormat;
  /** JPEG, lossy WebP and AVIF, 1 to 100. */
  quality?: number;
  /** WebP: lossless. */
  lossless?: boolean;
  /** AVIF: 1 (slowest, smallest) to 10 (fastest). */
  speed?: number;
  /** A project file (.glrx: the original, the recipe and a preview) instead of the picture. */
  project?: boolean;
  /**
   * Save next to the original: over the project the photo was opened from.
   * Save As: update the project already there under that name.
   */
  replace?: boolean;
  /**
   * Save next to original and Save As: what to do when the name is taken,
   * once asked (D-93). Left out, a taken name is a TakenError.
   */
  taken?: 'replace' | 'keep_both';
  /**
   * Download and Save next to original: the name typed in the Export sheet,
   * without the extension. Left out, the server picks the automatic name.
   */
  file_name?: string;
  /** Include location (D-109): the photo's GPS goes in with its camera info. */
  location?: boolean;
}

/** Where a photo was last saved on the server, for Save over (D-96). */
export interface LastSave {
  /** The file's name, as on disk. */
  file: string;
  /** Its folder, as shown. */
  folder: string;
  format: ExportFormat;
  project: boolean;
}

/** The Settings sheet's folders, relative to the server's home folder. */
export interface FolderSettings {
  library: string | null;
  export: string | null;
  /** Set when --root decides what Open browses (its path, for display). */
  fixed_root?: string | null;
  /** The desktop app's window only: folders beyond home other devices may
   *  browse, in full (D-101). */
  browse?: string[];
  /** The desktop app's window only: where downloads are saved (D-102);
   *  `default` when it is the system's Downloads folder. */
  downloads?: { dir: string; default: boolean };
  /** The desktop app's window only: how other devices reach this server
   *  (D-106). */
  serving?: ServingView;
}

/** How other devices reach the desktop app's server (D-106). */
export interface ServingView {
  /** Listening on the network (Open to other devices). */
  open: boolean;
  port: number;
  /** This computer's addresses for other devices, the LAN's first; empty
   *  while not open. */
  addresses: string[];
  token: string | null;
}

/** Folders inside a folder in a place (home, or one in config's `browse`,
 *  D-101), for the folder picker. Paths are relative to home ('' is home
 *  itself), or in full in another place. */
export interface FolderListing {
  path: string;
  parent: string | null;
  /** The top of the place this folder is in ('' for home). */
  root: string;
  dirs: { name: string; path: string }[];
  /** Every place the picker may open, home first. */
  places: { name: string; path: string }[];
}
