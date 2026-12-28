// Application state: the open photo, the recipe being edited, its undo
// history, and the live preview.
//
// Everything the UI shows is reactive ($state). Components call the methods
// here instead of mutating state themselves, so every edit goes through one
// place that schedules a re-render and records history.

import { inApp } from './desktop';
import { upgrade } from './upgrade';
import { recentered, tidyCopy, type Cutout } from 'rx-ui/collage';
import type { CollageMode, PieceShown } from 'rx-ui/collagehost';
import { addPiece, copyPieces, dropUnused, freeName, joinLists, listedAs, listsOf, LISTS, partsIn, pileOf, saveMask, savedLists, unlinkMask, useOf, usedOnce, usersOf, withPile, type CopyOf, type Placed } from 'rx-ui/lists';
import { onlyUsed } from './presetlists';
import { turnGroups, turnLists, turnRect, turnSteps, turnedSize, type TurnDir } from './turn';
import * as api from './api';
import { ApiError, TakenError, TooHeavyError } from './api';
import { History } from './history';
import { delivery } from './saved.svelte';
import { DELAY_MS, work } from './work.svelte';
import { LatestOnly } from './latest';
import { Background, Cache, around, gap, grid, levelOf, pixels, type Grid } from 'rx-ui/tiles';
import { ResultCache } from './results';
import type { JamName, Render } from './readout';
import {
  DEFAULT_TOOL,
  afterRemoval,
  cleanTool,
  emptyMask,
  fromPlain,
  insertOp,
  migrateMask,
  newComponent,
  pasteOps,
  plainOps,
  withKind,
  photoFrame,
  roundCoord,
  toPhoto,
  type PhotoFrame,
  type ToolState,
} from 'rx-ui/mask';
import { shapeKey, type Start } from 'rx-ui/mask';
import type { Picture } from 'rx-ui/maskcolor';
import type { Box as MaskBox, Light } from 'rx-ui/maskdraw';
import { readAlpha, readPicture } from './alpha';
import { usesSamples } from './palette';
import { brushKey, brushStrokes, cleanPullTool, isPin, moves, nextBrush, type PullSel, type PullTool } from './pull';
import { usesSeed } from './seed';
import { shakeParams } from './shake';
import { storageGet, storageSet } from './storage';
import * as groups from './groups';
import { JAM } from './words';
import { effectLabel, numberSteps, stepName, stepNumber } from './stepnames';
import { cropRect, validCrop } from 'rx-ui/crop';
import { letters, newText } from 'rx-ui/letters';
import { insideOf, stepKey, stepsFrom, thingUnder, viewOf, type Inside, type Thing } from 'rx-ui/layers';
import { fileSize, newFigure, noPaper, opened as openedPaper, paperShares, samePaper, tidied as tidyPaper, type Figure, type Paper } from 'rx-ui/paper';
import { LEVEL, invert, isLevel, mul, spinMatrix, tiltMatrix, turnTilt, type Line, type Mat, type Tilt } from 'rx-ui/tilt';
import { canvasOf } from './canvas';
import { cleanFrame, frameOf, moveTilted, photoTilt, tiltOf, tiltsResult, turnFrame } from './tilts';
import { CHANNELS_KEY, ENCODING_KEY, LAYOUT_KEY } from './groups';
import { layoutName, parseLayout } from './layout';
import { onlyKept, savesJams, withoutKeptJams } from './smush';
import { toggleSmooth } from 'rx-ui/shapes';
import { FIT, clampView, geometry, isZoomed, toggle, visible, type Geometry, type Point, type Rect, type Size, type View } from './view';
import type {
  Colored,
  Crop,
  Frame,
  SavedRecipe,
  AnyGroup,
  Channels,
  DocInfo,
  EffectInfo,
  ExportOptions,
  FolderSettings,
  SaveFormat,
  GroupDto,
  JamGroup,
  LastSave,
  ListedMask,
  Lists,
  Mask,
  MaskKind,
  MaskOp,
  NewShape,
  Stroke,
  PresetGroup,
  PresetInfo,
  PullMark,
  PullPin,
  PullStroke,
  PictureInfo,
  SoundInfo,
  RecipeDto,
  RecipeState,
  SmushDto,
  SmushState,
  ServerConfig,
  StepDto,
  StepState,
  WireStep,
} from './types';
import { cleanDevelop, isAsShot, isRawFormat, loadedDevelop } from './raw';

/** Recipe-wide encoding for new recipes, matching the CLI default. */
export const DEFAULT_ENCODING = 'u8';
/** Step parameter keys that override the recipe's encoding and channels. */
export { ENCODING_KEY, CHANNELS_KEY, LAYOUT_KEY };
/** Step key for how strongly the result is blended over the step's input. */
export const OPACITY_KEY = 'opacity';
/** How long the region band stays on the preview after a drag ends. */
const REGION_LINGER_MS = 900;
/** After the last change, wait this long before a sharper render (SPEC 10.2). */
const IDLE_MS = 250;
/** ...or this long before an exact one, for effects that need it. */
const EXACT_IDLE_MS = 600;
/**
 * After a one-off change (a step switched on or off) there is no stream
 * of changes to wait out: the exact render follows almost at once.
 */
const DISCRETE_IDLE_MS = 120;
/** A zoomed view that holds still this long asks for its sharp patch. */
const VIEW_SETTLE_MS = 150;

/**
 * The zoom prefetch (0.11.1, as photoRx 0.17.0's; photoRx's
 * docs/briefs/zoom-prefetch.md): zoomed in, the tiles around the view are
 * made in the background (rx-ui's `tiles`), so a pan shows sharp pieces
 * already made. `PREFETCH` is the one switch: off, the zoom works as
 * before, one patch for the screen.
 */
const PREFETCH = true;
/** After an edit, the background tiles wait until it is this old (a
 *  slider may still be moving: a tile rendering then would slow its next
 *  frame). After a zoom or a pan they start as soon as the screen is sharp. */
const PREFETCH_AFTER_EDIT_MS = 300;
/** Sharp pieces kept around the view: about two screens' worth at 100%
 *  on a phone, each 512 px square at most. */
const PIECES_MAX = 48;
/** A piece made at least this sharp counts as sharp enough (sizes round). */
const LEVEL_SLACK = 0.99;
const RECIPE_KEY = 'glitchrx.recipe';
const PICTURES_OPEN_KEY = 'glitchrx.picturesOpen';
const SOUNDS_OPEN_KEY = 'glitchrx.soundsOpen';

/** An export under way (D-85), as the server last reported it. */
export interface ExportRun {
  /** The id the server knows it by. */
  id: string;
  stage: 'render' | 'encode';
  /** Jams done, of `total` (0 until the server says). */
  done: number;
  total: number;
  /** What to say while encoding (the format), fixed when it starts. */
  encodeLabel: string;
}

/** A fresh export id: 16 hex digits. Not crypto.randomUUID, which plain-http LAN pages lack. */
function exportId(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');
}
/** The longest name a jam may have (MAX_NAME in recipe.rs). */
export const MAX_JAM_NAME = 60;
/** The open photo's server id, so a reload (iOS discards background tabs
 * often) can pick the same photo up again while the server still has it. */
const DOC_KEY = 'glitchrx.doc';
/** '1' once the work on the open photo is saved, so a reload does not ask
 *  about it again (see `unsaved`). */
const SAVED_KEY = 'glitchrx.saved';
const TOOL_KEY = 'glitchrx.maskTool';
/** Inches or centimeters, in the canvas's size. */
const UNIT_KEY = 'glitchrx.paperUnit';
const PULL_TOOL_KEY = 'glitchrx.pullTool';

function loadPullTool(): PullTool {
  try {
    return cleanPullTool(JSON.parse(storageGet(PULL_TOOL_KEY) ?? 'null'));
  } catch {
    return cleanPullTool(null);
  }
}

function loadTool(): ToolState {
  try {
    return cleanTool(JSON.parse(storageGet(TOOL_KEY) ?? 'null'));
  } catch {
    return { ...DEFAULT_TOOL };
  }
}

let uidCounter = 0;
/** Unique within this page. (crypto.randomUUID needs HTTPS; LAN use is HTTP.) */
const newUid = () => `s${Date.now().toString(36)}${(uidCounter++).toString(36)}`;

/** A piece's outline is drawn with the mask tools, which name what they work
 *  on by an id: a step, a group, or this, for the step and the piece's place
 *  among its pieces. */
const OUTLINE = 'outline:';
const outlineId = (uid: string, i: number) => `${OUTLINE}${i}:${uid}`;
/** The step and the place of the piece whose outline `id` is, if it is one. */
const outlined = (id: string | null): { uid: string; i: number } | null => {
  if (!id?.startsWith(OUTLINE)) return null;
  const [, i, uid] = id.split(':');
  return { uid, i: Number(i) };
};
/** A mask of the setlist's list as the thing being masked: its number there. */
const LISTED = 'listed:';
const listedId = (n: number) => `${LISTED}${n}`;
const listed = (id: string | null): number => (id?.startsWith(LISTED) ? Number(id.slice(LISTED.length)) : 0);
/** Whether a mask part has anything in it yet: a stroke, words, or an outline
 *  that closes. */
const drawn = (op: MaskOp) => (op.shape === 'text' ? !!op.words.trim() : op.shape === 'brush' ? op.stroke.length > 0 : op.shape === 'path' ? op.points.length > 2 : true);

/** Whether what runs before step `at` uses the named masks or pieces: if not,
 *  a change to one, as it is painted, does not change the picture there. */
const usesLists = (r: RecipeDto, at: number): boolean =>
  [...r.steps.slice(0, at), ...(r.groups ?? []), ...(r.smush?.jams ?? [])].some((s) => !!s.mask?.op?.length || ('pieces' in s && !!s.pieces?.length));

/** A short, typeable seed, like the CLI's. */
export const randomSeed = () => String(Math.floor(Math.random() * 1_000_000));

const emptyRecipe = (): RecipeState => ({ encoding: DEFAULT_ENCODING, channels: 1, steps: [] });

/**
 * A recipe from storage or a file, in the current shape. Recipes saved by
 * the 2a GUI carry `mode` and `restart` and no encoding; those fields are
 * dropped and the defaults filled in. Masks from before components had one
 * operation per brush stroke; those become brushes.
 */
function normalize(r: Partial<RecipeState> & { lists_version?: number }, effect: (id: string) => EffectInfo | undefined): RecipeState {
  const clean = (list: StepState[]) =>
    list
      .filter((s) => effect(s.effect))
      .map((s) => upgrade(s, effect(s.effect)))
      .map((s) => (s.mask ? { ...s, mask: migrateMask(s.mask) } : s))
      .map(pinsAmongStrokes);
  const smush = cleanSmush(r.smush);
  // A smush's kept jams come first, as they will after an unsmush: their
  // groups are tidied with the jams below.
  const kept = smush ? clean(smush.jams) : [];
  const tidied = groups.tidy([...kept, ...clean(r.steps ?? [])], groups.cleanGroups(r.groups));
  const work = typeof r.work_size === 'number' && r.work_size >= 64 ? Math.round(r.work_size) : undefined;
  return {
    encoding: typeof r.encoding === 'string' ? r.encoding : DEFAULT_ENCODING,
    channels: r.channels === 2 || r.channels === 3 ? r.channels : 1,
    ...(typeof r.layout === 'string' && r.layout !== 'normal' ? { layout: layoutName(parseLayout(r.layout)) } : {}),
    ...(work ? { work_size: work } : {}),
    ...(work && r.scale_back === true ? { scale_back: true } : {}),
    ...(validCrop(r.crop) ? { crop: { ...r.crop } } : {}),
    ...(validCrop(r.crop) && r.crop_result === true ? { crop_result: true } : {}),
    ...(cleanFrame(r.frame) ? { frame: cleanFrame(r.frame) } : {}),
    ...(r.paper && Array.isArray(r.paper.border) && tidyPaper(r.paper) ? { paper: tidyPaper(r.paper) } : {}),
    ...(cleanDevelop(r.develop) ? { develop: cleanDevelop(r.develop) } : {}),
    ...(cleanPictures(r.pictures) ? { pictures: cleanPictures(r.pictures) } : {}),
    ...(cleanPictures(r.sounds) ? { sounds: cleanPictures(r.sounds) } : {}),
    ...savedLists(r),
    steps: tidied.steps.slice(kept.length),
    groups: tidied.groups,
    ...(smush ? { smush: { ...smush, jams: tidied.steps.slice(0, kept.length) } } : {}),
  };
}

/** A smush read back from storage, or nothing when it is not one. */
function cleanSmush(v: unknown): SmushState | undefined {
  if (!v || typeof v !== 'object') return undefined;
  const s = v as Partial<SmushState>;
  if (typeof s.picture !== 'string' || !s.picture.startsWith('blake3:')) return undefined;
  if (typeof s.count !== 'number' || !Number.isInteger(s.count) || s.count < 1) return undefined;
  return {
    picture: s.picture,
    count: s.count,
    ...(typeof s.bytes === 'number' && s.bytes > 0 ? { bytes: s.bytes } : {}),
    jams: Array.isArray(s.jams) ? s.jams : [],
    ...(s.keep === false ? { keep: false } : {}),
  };
}

/** A group read from a setlist (0.10.0) as the app holds it, named if it was not. */
function jamGroupFrom(g: GroupDto, i: number): JamGroup {
  const o = g.opacity;
  return {
    id: newUid(),
    name: typeof g.name === 'string' && g.name.trim() ? g.name.trim() : `Group ${i + 1}`,
    ...(typeof o === 'number' && o >= 0 && o < 1 ? { opacity: o } : {}),
    ...(g.mask ? { mask: g.mask } : {}),
  };
}

/** A recipe's pictures (or sounds), fingerprint to name, or nothing when it has none. */
function cleanPictures(p: unknown): Record<string, string> | undefined {
  if (!p || typeof p !== 'object') return undefined;
  const out: Record<string, string> = {};
  for (const [id, name] of Object.entries(p as Record<string, unknown>)) {
    if (id.startsWith('blake3:') && typeof name === 'string') out[id] = name;
  }
  return Object.keys(out).length ? out : undefined;
}

/**
 * Pins kept apart (`pin`), as the GUI kept them before D-68, joined to the
 * end of the step's marks: they ran after the strokes, so the picture
 * stays the same.
 */
function pinsAmongStrokes<S extends { pull?: PullMark[] }>(s: S): S {
  const { pin, ...rest } = s as S & { pin?: PullPin[] };
  if (!pin) return s;
  const pull = [...(s.pull ?? []), ...pin];
  return (pull.length ? { ...rest, pull } : rest) as S;
}

/** A brush size, rounded as the recipe keeps it. */
const roundSize = (v: number) => Math.max(0.0001, Math.round(v * 10000) / 10000);

/**
 * The recipe with each step's effect version written in, as it is kept in
 * the browser, so a later build can tell an old step from a current one
 * (0.11.1, as photoRx 0.17.0's `stamped`). Steps made by this build carry
 * no version until then.
 */
function stamped(r: RecipeState, effect: (id: string) => EffectInfo | undefined): RecipeState {
  const stamp = (list: StepState[]) =>
    list.map((s) => (s.effect_version !== undefined ? s : { ...s, effect_version: effect(s.effect)?.version }));
  // And what its masks in Masks read (`savedLists`).
  const lists = r.masks ? { lists_version: LISTS } : {};
  return { ...r, ...lists, steps: stamp(r.steps), ...(r.smush ? { smush: { ...r.smush, jams: stamp(r.smush.jams) } } : {}) };
}

interface Box {
  w: number;
  h: number;
  dpr: number;
}

/**
 * The zoomed view's sharp patch: part of a full-resolution render (or of
 * the original) covering what was on screen. `rect` places it, in
 * fractions of the photo; `rev` is the recipe revision it shows.
 */
export interface Patch {
  url: string;
  rect: Rect;
  rev: number;
  /** The zoom prefetch (0.11.1): screen pixels per picture pixel it was
   *  made at (rx-ui's tile level), and the recipe it shows, as JSON: what
   *  decides whether it still counts as made. */
  level?: number;
  recipe?: string;
  /** The size of the canvas it is a part of. */
  canvas: Size;
}

/**
 * What the stage shows from Crop being pressed until the new render comes
 * (from photoRx 0.18.0): the crop screen's own picture, cut by the page.
 * `size` is the picture's, `matrix` tilts it, and turns it if it is behind by
 * a quarter turn, and `crop` is the part kept, in the photo's pixels.
 */
interface JustCropped {
  url: string;
  size: Size;
  matrix: number[][] | null;
  crop: Rect;
  /** The canvas its render will fill, and the revision that render shows. */
  canvas: Size;
  rev: number;
}

/** A patch's pixel rectangle as fractions of the photo. */
export function fractions(px: { x: number; y: number; w: number; h: number }, size: Size): Rect {
  return { x: px.x / size.w, y: px.y / size.h, w: px.w / size.w, h: px.h / size.h };
}

export class App {
  config = $state<ServerConfig | null>(null);
  effects = $state<EffectInfo[]>([]);
  doc = $state<DocInfo | null>(null);
  recipe = $state<RecipeState>(emptyRecipe());

  /** Blob URLs of the latest glitched preview and of the original. */
  imageUrl = $state<string | null>(null);
  originalUrl = $state<string | null>(null);
  /**
   * The canvas each was rendered for. A crop, a turn or an undo changes the
   * recipe's canvas at once, but the picture only when its render comes:
   * until then it keeps its own shape, or it would be stretched into the
   * new one.
   */
  private imageCanvas = $state<Size | null>(null);
  private originalCanvas = $state<Size | null>(null);
  /** The crop just made, until its render comes. */
  justCropped = $state.raw<JustCropped | null>(null);
  /** Showing the original (before/after). */
  comparing = $state(false);
  /** A setting shown at its default while its name is held (a peek);
   *  the value it had waits here, outside the recipe and its history. */
  peek = $state<{ uid: string; name: string; value: string } | null>(null);
  /**
   * The photo on the whole screen: the bars and the step panel hidden.
   * Not while masking or cropping, which need the top bar.
   */
  fullView = $state(false);

  busy = $state(false);
  /** A long-running action (opening a photo) in progress, for the UI to show. */
  working = $state<string | null>(null);
  /**
   * A picture of the photo being opened, shown until its first render
   * arrives (sharpen-in, from photoRx 0.14.0's D-80): the file browser's
   * thumbnail, or an uploaded JPEG or PNG itself. `local` ones are object
   * URLs, revoked when done. None when the browser cannot draw the file
   * (a raw from the device, a TIFF).
   */
  standIn = $state<{ url: string; local: boolean } | null>(null);
  private standInAt = 0;
  /** The render that took over from a stand-in shown long enough to go
   *  soft (200 ms): it sharpens in rather than popping in. */
  sharpenUrl = $state<string | null>(null);
  /** The export under way (D-85): what the pill at the top of the photo shows. */
  exportRun = $state<ExportRun | null>(null);
  /** How the last export ended ("Saved ..."), shown in the pill for a moment. */
  exportNote = $state<string | null>(null);
  private exportNoteTimer: ReturnType<typeof setTimeout> | undefined;
  renderMs = $state<number | null>(null);
  /** What the last render did, jam by jam, for the opened bottom bar. */
  lastRender = $state.raw<Render | null>(null);
  /** The last approximate render: how quick an edit is while it changes. */
  lastLive = $state.raw<{ ms: number; w: number; h: number } | null>(null);
  /** The picture on screen came from the results kept in the browser. */
  remembered = $state(false);
  /** How the whole-picture preview was rendered. */
  private baseQuality = $state<'fast' | 'full' | 'exact'>('fast');
  /** Zoom and pan (SPEC 9.6). Zoom 1 fits the picture in the stage. */
  view = $state<View>(FIT);
  /** Sharp patches for the zoomed view: the glitch, and the original. */
  crop = $state<Patch | null>(null);
  originalCrop = $state<Patch | null>(null);
  /** Set when the last preview ran over the time budget: the message. */
  heavy = $state<string | null>(null);
  /** A region being dragged, in percent, for the preview to draw. */
  regionHint = $state<{ s: number; e: number } | null>(null);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  /**
   * What the server holds of each picture the setlist names (0.10.0):
   * null when it does not hold it (missing), absent until asked.
   */
  pictureInfo = $state<Record<string, PictureInfo | null>>({});
  /** The Pictures card is open (under the Source card);
   *  remembered on this device. */
  picturesOpen = $state(storageGet(PICTURES_OPEN_KEY) === '1');
  /** Bumped when a picture is added while the card is folded: the
   *  button's count gives a small pop. */
  picturesPop = $state(0);
  /**
   * Asking for a picture to add (the Open dialog in its Add Picture form);
   * `forStep` is the jam that gets it, when asked from a jam's picker.
   */
  pictureAsk = $state<{ forStep?: string } | null>(null);
  /** Pictures being added right now, for the card's placeholders. */
  picturesAdding = $state(0);
  /** What the server holds of each sound the setlist names, as pictureInfo. */
  soundInfo = $state<Record<string, SoundInfo | null>>({});
  /** The Sounds card is open (it and the Pictures card take turns). */
  soundsOpen = $state(storageGet(SOUNDS_OPEN_KEY) === '1' && storageGet(PICTURES_OPEN_KEY) !== '1');
  /** As picturesPop, for the Sounds button. */
  soundsPop = $state(0);
  /** Sounds being decoded right now, by file name, for the card's placeholders. */
  soundsAdding = $state<string[]>([]);
  /**
   * The second input each jam with a choice of one shows (the vocoder's
   * Picture | Sound switch), when it is not given by the jam: a jam with
   * a sound picked is on Sound whatever this says. Not part of history.
   */
  secondInput = $state<Record<string, 'picture' | 'sound'>>({});
  /** A jam's sound put aside by switching it to Picture, for switching back. */
  private parkedSound: Record<string, string> = {};
  /**
   * A finished export waiting for a tap to open the share sheet. Sharing
   * must start from a tap, and a full-resolution render outlasts the one
   * that started it, so the status bar offers a Save button instead.
   * Over plain HTTP a phone has no share sheet: then it is the export's
   * download link, and Save opens it in the viewer (D-92).
   */
  ready = $state<File | api.DownloadLink | null>(null);

  /** The export shown in the save viewer (SaveViewer.svelte), if open. */
  viewing = $state<api.DownloadLink | null>(null);

  canUndo = $state(false);
  canRedo = $state(false);

  /** Saved presets, as last listed. */
  presets = $state<PresetInfo[]>([]);

  /** The mask being edited on the preview: the id of what holds it, which is one
   *  of the setlist's masks (`listedId`), a Collage piece's outline, or a jam or
   *  a group that has its own from an older setlist. */
  masking = $state<string | null>(null);
  /** The jam or group whose card it was opened from, if any. */
  private maskFrom = $state<string | null>(null);
  /** The name being typed for it; leaving it gives it that name. */
  maskDraft = $state<string | null>(null);
  /** That mask as it was when it was opened, or last given a name: what the
   *  others keep when this one becomes another mask (`splitMask`). */
  private maskWas: Mask | null = null;
  /** It was made just now, by its number: with nothing drawn, it goes again. */
  private maskNew = 0;
  /** The pull step being drawn on the preview, by uid (SPEC 8.2). */
  pulling = $state<string | null>(null);
  /** The pull brush (per device, not in the recipe). */
  pullTool = $state<PullTool>(loadPullTool());

  /**
   * Histograms of the picture as it reaches a step, for the curves editor
   * (6b). Measured on the preview, so it is quick; null if it cannot be had.
   */
  async histogram(uid: string): Promise<api.Histogram | null> {
    const doc = this.doc;
    const at = this.recipe.steps.findIndex((s) => s.uid === uid);
    if (!doc || at < 0) return null;
    // The request holds the enabled steps only; count those before it.
    const index = this.recipe.steps.slice(0, at).filter((s) => s.enabled).length;
    const { w, h } = this.target('fast');
    try {
      return await api.histogram(doc.id, this.dto(), index, w, h);
    } catch {
      return null; // too heavy, or the photo went away: no histogram
    }
  }

  /**
   * The step cards that are open, by step uid (view state: not in history).
   * One at a time, to keep the list short: opening one folds the others, and
   * steps that arrive together (a setlist, a project) come folded. Only the
   * title bar's key opens them all.
   */
  opened = $state<Record<string, boolean>>({});

  toggleOpen(uid: string): void {
    if (this.opened[uid]) {
      delete this.opened[uid];
      this.refreshCuts();
    } else this.openOnly(uid);
  }

  private openOnly(uid: string): void {
    // A card being worked on (its mask, its pieces) is done as it folds.
    if (this.recipe.steps.some((s) => s.uid !== uid && this.opened[s.uid] && this.worksOn(s.uid))) this.endWork();
    this.opened = { [uid]: true };
    this.refreshCuts();
  }

  /** Groups' panels folded shut, by group id: these fold on their own. */
  collapsed = $state<Record<string, boolean>>({});

  toggleCollapsed(uid: string): void {
    if (this.collapsed[uid]) delete this.collapsed[uid];
    else this.collapsed[uid] = true;
  }

  /** Step cards whose Toolbox is open, by step uid:
   *  closed unless opened (photoRx 0.10.0's cards, Phil 2026-12-05), view
   *  state, not in history. */
  toolboxOpen = $state<Record<string, boolean>>({});

  toggleToolbox(uid: string): void {
    if (this.toolboxOpen[uid]) delete this.toolboxOpen[uid];
    else this.toolboxOpen[uid] = true;
  }

  /** Every step's card is folded shut. */
  get allCollapsed(): boolean {
    const steps = this.recipe.steps;
    return steps.length > 0 && steps.every((s) => !this.opened[s.uid]);
  }

  /** Fold every card shut, or open them all. */
  setAllCollapsed(shut: boolean): void {
    // The smushed jams too, so they come back from Unsmush as the rest are.
    const all = [...(this.recipe.smush?.jams ?? []), ...this.recipe.steps];
    this.opened = shut ? {} : Object.fromEntries(all.map((s) => [s.uid, true]));
    this.collapsed = {};
    this.refreshCuts();
  }
  /**
   * The mask component being edited (its index in the mask), or null.
   * Its handles show on the photo, and the photo's gestures act on it.
   */
  activeOp = $state<number | null>(null);
  /**
   * Every selected component (the active one included). Opacity and
   * feather changes, copy and cut apply to all of them; a long press adds
   * to the selection.
   */
  selected = $state<number[]>([]);
  /** Components copied or cut, ready to paste into any step's mask. */
  maskClipboard = $state<MaskOp[]>([]);
  /**
   * The active pen path is still being drawn: taps on the photo add points
   * until the first one is tapped again (or Finish). A path with fewer
   * than three points starts out this way.
   */
  penPlacing = $state(false);
  /** The pen point last touched on the active path, for Remove and Corner / Smooth. */
  penPoint = $state<number | null>(null);
  /**
   * A save's name is taken (D-93): the question TakenDialog shows, and
   * where its answer goes (null is Cancel).
   */
  askTaken = $state<{ file: string; replaceable: boolean; project: boolean; answer: (a: 'replace' | 'keep_both' | null) => void } | null>(
    null,
  );
  /** Brush and gradient settings for painting masks. */
  tool = $state<ToolState>(loadTool());
  /** The color in hand, of the active color range. */
  colorPin = $state<number | null>(null);
  /**
   * The pictures its color and brightness parts read: the original, and the
   * one that reaches the masked jam. The page draws the whole mask by itself
   * (rx-ui's maskdraw, the engine's own math).
   */
  maskPictures = $state.raw<{ original: Picture | null; step: Picture | null }>({ original: null, step: null });
  /** The mask's picture is about to be drawn, which holds up the page (rx-ui's
   *  MaskHost): the working line shows at once. */
  drawingMask = (): (() => void) => work.begin(true);
  /** The mask's refined parts, as the engine draws them (rx-ui's MaskHost). */
  maskEdges = $state.raw<ReadonlyMap<string, Light>>(new Map());
  /**
   * Revisions: `revision` counts recipe changes; `imageRevision` says which
   * one the shown preview was rendered from. With the mask hidden, the
   * painter keeps a fresh stroke on screen until a render includes it.
   */
  revision = $state(0);
  imageRevision = $state(0);

  private history = new History(JSON.stringify(emptyRecipe()));
  private queue = new LatestOnly(() => this.idle());
  /** Exact pictures already seen, so going back to one is instant. */
  private results = new ResultCache();
  /** How many finished pictures the browser keeps, and their bytes. */
  get resultsKept(): { count: number; bytes: number } {
    return { count: this.results.size, bytes: this.results.byteSize };
  }
  /** What the render behind each of those did, for as long as it is kept. */
  private madeBy = new WeakMap<Blob, Render>();
  /** Crops have their own lane, so a pan never waits behind a render. */
  private cropQueue = new LatestOnly(() => this.idle());
  private pictureQueue = new LatestOnly(() => this.idle());
  private pictureKeys = { original: '', step: '' };
  /** What each of `maskEdges` was asked with. */
  private edgeKeys = new Map<string, string>();
  private edgeQueue = new LatestOnly(() => this.idle());
  box = $state<Box>({ w: 0, h: 0, dpr: 1 });
  /** The stage's size when the picture on screen was asked for. */
  private renderedBox: Box = { w: 0, h: 0, dpr: 1 };
  private resizeTimer: ReturnType<typeof setTimeout> | undefined;
  private idleTimer: ReturnType<typeof setTimeout> | undefined;
  private viewTimer: ReturnType<typeof setTimeout> | undefined;
  private originalKey = '';
  private cropKey = '';
  private originalCropKey = '';
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  private regionTimer: ReturnType<typeof setTimeout> | undefined;

  /** Load server config and the effect registry, and restore the last recipe. */
  async init(): Promise<void> {
    try {
      const [config, effects] = await Promise.all([api.getConfig(), api.getEffects()]);
      this.config = config;
      this.effects = effects;
    } catch (e) {
      this.fail(e);
      return;
    }
    letters.from({ fonts: api.getFonts, draw: api.drawLetters });
    // The photo first: the last jams are only shown on it.
    const docId = storageGet(DOC_KEY);
    if (docId) {
      try {
        this.doc = await api.getDoc(docId);
      } catch {
        // Closed or the server restarted: start empty.
      }
    }
    const saved = storageGet(RECIPE_KEY);
    if (saved) {
      try {
        this.recipe = normalize(JSON.parse(saved), (e) => this.effect(e));
        this.history = new History(this.snapshot());
        void this.checkPictures();
        void this.checkSounds();
      } catch {
        // A stale or corrupt saved recipe is simply ignored.
      }
    }
    if (!this.doc) this.setAside();
    else if (storageGet(SAVED_KEY) === '1') this.savedSnap = this.snapshot();
    // The desktop app started with a file (a double-clicked project): that
    // comes first. On a Mac the file can also arrive later, while the app
    // runs (Finder sends it as an event); the app then tells the page.
    if (this.desktop) {
      window.addEventListener('glitchrx-launch', () => void this.openLaunched());
      if (await this.openLaunched()) return;
    }
    if (this.doc) this.render('full');
  }

  /** Desktop app: open the file it was started with, if there is one
   *  still waiting; whether there was. */
  private async openLaunched(): Promise<boolean> {
    try {
      const launched = await api.desktopLaunch();
      if (!launched) return false;
      if (!(await this.mayReplace())) return true;
      await this.opening(launched.project ?? launched.name, async () => launched);
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  effect(id: string): EffectInfo | undefined {
    return this.effects.find((e) => e.id === id);
  }

  /** Whether a new seed would change this step's result. */
  /** Whether a step lands in bands (hits above 0) rather than on the whole picture. */
  banded(step: StepState): boolean {
    const spec = this.effect(step.effect)?.params.find((p) => p.name === 'hits');
    return Number(step.params.hits ?? spec?.default ?? '0') > 0;
  }

  /** Hits a step had before its bands were switched off, to restore them. */
  private lastHits: Record<string, string> = {};

  /**
   * Bands on or off (D-56). Every effect starts on the whole picture;
   * switching bands on scatters it in 4 seeded bands (or the number it had
   * before they were switched off).
   */
  setBands(uid: string, on: boolean): void {
    const s = this.step(uid);
    if (!s) return;
    if (on) {
      this.setParam(uid, 'hits', this.lastHits[uid] ?? '4');
    } else {
      if (s.params.hits) this.lastHits[uid] = s.params.hits;
      this.setParam(uid, 'hits', '0');
    }
  }

  seeded(step: StepState): boolean {
    return usesSeed(step.params, this.effect(step.effect));
  }

  /**
   * Whether the preview should settle to an exact render once changes
   * stop: whenever any step runs. A live preview glitches a screen-sized
   * copy, and pixel-level texture cannot scale with it, so only a
   * full-resolution render shows what the export will be (Phil,
   * 2026-11-22: exports did not match what he had liked on screen). On
   * 20-26 MP photos that render takes about 0.3-1.6 s.
   */
  get needsExact(): boolean {
    return this.recipe.steps.some((s) => s.enabled);
  }

  // -------------------------------------------------------------------------
  // Pictures (0.10.0): the setlist's other pictures, for jams such as the
  // vocoder. The setlist names them by fingerprint; the server holds them.

  /** The setlist's pictures, in the order they were added. */
  get pictures(): { id: string; name: string }[] {
    return Object.entries(this.recipe.pictures ?? {}).map(([id, name]) => ({ id, name }));
  }

  /** Whether the server does not hold this picture (known missing). */
  pictureMissing(id: string): boolean {
    return this.pictureInfo[id] === null;
  }

  /** The jams using a picture, by name ("vocoder, vocoder-2"), or '' when none does. */
  pictureUsers(id: string): string {
    const steps = this.recipe.steps;
    return steps
      .filter((s) => this.effect(s.effect)?.params.some((p) => p.kind === 'picture' && s.params[p.name] === id))
      .map((s) => stepName(s, steps))
      .join(', ');
  }

  togglePictures(open = !this.picturesOpen): void {
    this.picturesOpen = open;
    storageSet(PICTURES_OPEN_KEY, open ? '1' : '0');
    if (open && this.soundsOpen) this.toggleSounds(false);
  }

  /** Open the Add Picture dialog; from a jam's picker, that jam gets it. */
  askForPicture(forStep?: string): void {
    this.pictureAsk = forStep ? { forStep } : {};
  }

  /** Add a picture from this device (Add Picture's From Device). */
  async addPictureFile(file: File, forStep?: string): Promise<void> {
    await this.addingPicture(() => api.uploadPicture(file), forStep);
  }

  /** Add a picture from the server's library. */
  async addPicturePath(path: string, forStep?: string): Promise<void> {
    await this.addingPicture(() => api.openServerPicture(path), forStep);
  }

  private async addingPicture(load: () => Promise<PictureInfo>, forStep?: string): Promise<void> {
    this.picturesAdding++;
    try {
      const info = await load();
      this.pictureInfo[info.id] = info;
      // The same picture twice is one entry, under its first name.
      if (!this.recipe.pictures?.[info.id]) {
        this.recipe.pictures = { ...(this.recipe.pictures ?? {}), [info.id]: info.name };
        if (!this.picturesOpen) this.picturesPop++;
      }
      const step = forStep ? this.step(forStep) : undefined;
      const spec = step && this.effect(step.effect)?.params.find((p) => p.kind === 'picture');
      if (step && spec) step.params[spec.name] = info.id;
      this.changed();
    } catch (e) {
      this.fail(e);
    } finally {
      this.picturesAdding--;
    }
  }

  /**
   * Take a picture off the card. Not while a jam uses it: the jam would
   * have nothing to work with. Undo brings it back.
   */
  removePicture(id: string): void {
    if (this.pictureUsers(id) || !this.recipe.pictures?.[id]) return;
    const { [id]: _gone, ...rest } = this.recipe.pictures;
    if (Object.keys(rest).length) this.recipe.pictures = rest;
    else delete this.recipe.pictures;
    this.changed();
  }

  /**
   * Ask the server about every picture the setlist names that it has not
   * been asked about: it may have it from earlier, or from the project
   * just opened. The rest are missing.
   */
  async checkPictures(): Promise<void> {
    const ids = new Set(Object.keys(this.recipe.pictures ?? {}));
    for (const s of this.recipe.steps) {
      for (const p of this.effect(s.effect)?.params ?? []) {
        if (p.kind === 'picture' && s.params[p.name]) ids.add(s.params[p.name]);
      }
    }
    for (const id of ids) {
      if (id in this.pictureInfo) continue;
      try {
        this.pictureInfo[id] = await api.getPicture(id);
      } catch {
        // Unreachable server: ask again next time.
      }
    }
  }

  /** A render said these pictures are missing (the server was restarted, say). */
  private notePictures(missing: string[]): void {
    for (const id of missing) if (this.pictureInfo[id] !== null) this.pictureInfo[id] = null;
  }

  // -------------------------------------------------------------------------
  // Sounds (0.10.0): songs and recordings a jam can use in place of its
  // second picture (the vocoder's). Kept as pictures are: the setlist
  // names them by fingerprint, the server holds their samples.

  /** The setlist's sounds, in the order they were added. */
  get sounds(): { id: string; name: string }[] {
    return Object.entries(this.recipe.sounds ?? {}).map(([id, name]) => ({ id, name }));
  }

  /** Whether the server does not hold this sound (known missing). */
  soundMissing(id: string): boolean {
    return this.soundInfo[id] === null;
  }

  /** The jams using a sound, by name, or '' when none does. */
  soundUsers(id: string): string {
    const steps = this.recipe.steps;
    return steps
      .filter((s) => this.effect(s.effect)?.params.some((p) => p.kind === 'sound' && s.params[p.name] === id))
      .map((s) => stepName(s, steps))
      .join(', ');
  }

  toggleSounds(open = !this.soundsOpen): void {
    this.soundsOpen = open;
    storageSet(SOUNDS_OPEN_KEY, open ? '1' : '0');
    if (open && this.picturesOpen) this.togglePictures(false);
  }

  /**
   * Add a sound from this device; from a jam's picker, that jam gets it.
   * Decoding a long MP3 takes the server a few seconds.
   */
  async addSoundFile(file: File, forStep?: string): Promise<void> {
    this.soundsAdding = [...this.soundsAdding, file.name];
    try {
      const info = await api.uploadSound(file);
      this.soundInfo[info.id] = info;
      if (!this.recipe.sounds?.[info.id]) {
        this.recipe.sounds = { ...(this.recipe.sounds ?? {}), [info.id]: info.name };
        if (!this.soundsOpen) this.soundsPop++;
      }
      const step = forStep ? this.step(forStep) : undefined;
      const spec = step && this.effect(step.effect)?.params.find((p) => p.kind === 'sound');
      if (step && spec) step.params[spec.name] = info.id;
      this.changed();
    } catch (e) {
      this.fail(e);
    } finally {
      const i = this.soundsAdding.indexOf(file.name);
      this.soundsAdding = this.soundsAdding.filter((_, k) => k !== i);
    }
  }

  /** Take a sound off the card, as removePicture. */
  removeSound(id: string): void {
    if (this.soundUsers(id) || !this.recipe.sounds?.[id]) return;
    const { [id]: _gone, ...rest } = this.recipe.sounds;
    if (Object.keys(rest).length) this.recipe.sounds = rest;
    else delete this.recipe.sounds;
    this.changed();
  }

  /** Ask the server about the sounds the setlist names, as checkPictures. */
  async checkSounds(): Promise<void> {
    const ids = new Set(Object.keys(this.recipe.sounds ?? {}));
    for (const s of this.recipe.steps) {
      for (const p of this.effect(s.effect)?.params ?? []) {
        if (p.kind === 'sound' && s.params[p.name]) ids.add(s.params[p.name]);
      }
    }
    for (const id of ids) {
      if (id in this.soundInfo) continue;
      try {
        this.soundInfo[id] = await api.getSound(id);
      } catch {
        // Unreachable server: ask again next time.
      }
    }
  }

  /** A render said these sounds are missing. */
  private noteSounds(missing: string[]): void {
    for (const id of missing) if (this.soundInfo[id] !== null) this.soundInfo[id] = null;
  }

  /** The name of a step's sound parameter, if its effect takes one. */
  soundParam(step: StepState | undefined): string | undefined {
    return step && this.effect(step.effect)?.params.find((p) => p.kind === 'sound')?.name;
  }

  /** The second input a jam shows: Sound whenever it has a sound picked. */
  inputOf(step: StepState): 'picture' | 'sound' {
    const name = this.soundParam(step);
    if (name && step.params[name]) return 'sound';
    return this.secondInput[step.uid] ?? 'picture';
  }

  /**
   * Switch a jam between its picture and a sound. Since a sound beats a
   * picture, going to Picture takes the sound off the jam (one history
   * entry); it is put aside, and coming back to Sound brings it back.
   */
  setSecondInput(uid: string, which: 'picture' | 'sound'): void {
    const step = this.step(uid);
    const name = this.soundParam(step);
    if (!step || !name) return;
    this.secondInput[uid] = which;
    const current = step.params[name];
    if (which === 'picture' && current) {
      this.parkedSound[uid] = current;
      this.setParam(uid, name, null);
    } else if (which === 'sound' && !current && this.parkedSound[uid] && this.recipe.sounds?.[this.parkedSound[uid]]) {
      this.setParam(uid, name, this.parkedSound[uid]);
    }
  }

  // -------------------------------------------------------------------------
  // Opening photos

  async openFile(file: File): Promise<void> {
    // The browser draws these itself, so the photo shows while it uploads.
    const drawable = /^image\/(jpeg|png|webp|avif|gif)$/.test(file.type);
    this.setStandIn(drawable ? { url: URL.createObjectURL(file), local: true } : null);
    await this.opening(file.name, () => api.uploadPhoto(file));
  }

  async openPath(path: string): Promise<void> {
    this.setStandIn({ url: api.thumbUrl(path), local: false });
    await this.opening(path, () => api.openServerPhoto(path));
  }

  private setStandIn(s: { url: string; local: boolean } | null): void {
    if (this.standIn?.local) URL.revokeObjectURL(this.standIn.url);
    this.standIn = s;
    if (s) this.standInAt = performance.now();
  }

  /** Desktop app: pick a photo with the system's Open dialog. */
  async openNative(): Promise<void> {
    if (!(await this.mayReplace())) return;
    let doc: DocInfo | null;
    try {
      doc = await api.desktopOpen(this.config?.pictures ?? null);
    } catch (e) {
      this.fail(e);
      return;
    }
    if (doc) await this.opening(doc.name, async () => doc);
  }

  /** Running inside the desktop app's window, with the system's file
   *  dialogs (which the page opens through the app, D-106). */
  get desktop(): boolean {
    return (this.config?.desktop ?? false) && inApp();
  }

  // -- Unsaved work ----------------------------------------------------------

  /** The recipe as it was when last saved, or as the open photo came. */
  private savedSnap: string | null = null;
  /** What the export under way holds, and the finished one waiting on a
   *  phone: they count as saved once they are out of the app. */
  private exportSnap: string | null = null;
  private readySnap: string | null = null;

  /** The question UnsavedDialog shows before the work is replaced. */
  askUnsaved = $state<{ answer: (a: 'save' | 'discard' | null) => void } | null>(null);

  /** Whether opening another photo would lose work: something was made of
   *  this one, and it changed since it was opened or last saved. */
  get unsaved(): boolean {
    const r = this.recipe;
    const work = r.steps.length || r.masks?.length || r.smush || r.crop || r.frame || r.paper || !isAsShot(r.develop);
    return !!this.doc && !!work && this.snapshot() !== this.savedSnap;
  }

  /** The work in this snapshot is saved. */
  private markSaved(snap: string | null): void {
    if (snap === null) return;
    this.savedSnap = snap;
    this.noteSaved();
  }

  private noteSaved(): void {
    storageSet(SAVED_KEY, this.unsaved ? '0' : '1');
  }

  /**
   * Before another photo takes the open one's place: true to go on. With
   * unsaved work it asks; Save opens the Export window instead (App hears
   * `wantExport`), and the photo is opened again afterwards.
   */
  async mayReplace(): Promise<boolean> {
    if (!this.unsaved) return true;
    if (this.askUnsaved) return false; // asked already
    const a = await new Promise<'save' | 'discard' | null>((resolve) => {
      this.askUnsaved = {
        answer: (a) => {
          this.askUnsaved = null;
          resolve(a);
        },
      };
    });
    if (a === 'save') {
      this.endWork();
      this.wantExport = true;
    }
    return a === 'discard';
  }

  /** Save was picked: App opens the Export window. */
  wantExport = $state(false);

  /** Jams were set aside with no photo open; the next one says so. */
  private aside = false;

  /**
   * No photo is open (the server restarted, or closed it): an empty list,
   * rather than jams with nothing to run on. They are only set aside: the
   * browser still has them, and once a photo is open one undo brings them
   * back. The crop and the like were the lost photo's, so they go in an
   * entry of their own, before the jams.
   */
  private setAside(): void {
    this.endWork();
    this.stopEditingSteps();
    const had = this.recipe.steps.length || this.recipe.masks?.length || this.recipe.smush;
    const r = $state.snapshot(this.recipe) as RecipeState;
    if (r.smush?.jams.length) r.steps = [...r.smush.jams, ...r.steps];
    for (const k of ['crop', 'crop_result', 'frame', 'paper', 'develop', 'smush'] as const) delete r[k];
    this.history.commit(JSON.stringify(r));
    for (const k of ['groups', 'masks', 'pieces'] as const) delete r[k];
    r.steps = [];
    this.history.commit(JSON.stringify(r));
    this.recipe = r;
    this.revision++;
    this.aside ||= !!had;
    this.undoable();
  }

  /** Undo and redo, for the buttons: there is nothing to undo onto without a photo. */
  private undoable(): void {
    this.canUndo = !!this.doc && this.history.canUndo;
    this.canRedo = !!this.doc && this.history.canRedo;
  }

  private async opening(label: string, load: () => Promise<DocInfo>): Promise<void> {
    this.working = `Opening ${label}`;
    try {
      const doc = await load();
      const { recipe: brought, ...info } = doc;
      this.doc = info;
      this.continueFrom = doc.recipes ?? [];
      storageSet(DOC_KEY, doc.id);
      this.view = FIT;
      this.dropCrops();
      if (brought) {
        // A project (D-63) brings its own steps; undo goes back to the last ones.
        this.loadRecipe(brought, undefined, true);
      } else {
        // A crop (and a turn) belongs to the photo it was made on: a new
        // photo starts uncropped and level.
        this.dropCrop();
        this.dropDevelop();
        this.dropSmush();
        // So do the steps and masks.
        this.dropSteps();
      }
      // As the photo came: nothing to save yet.
      this.keep(this.snapshot());
      this.markSaved(this.snapshot());
      this.undoable();
      if (this.aside && !brought) this.flash('Your last jams were set aside. Undo brings them back.');
      this.aside = false;
      this.setImage(null);
      this.setOriginal(null, '');
      this.endCollage();
      this.setCuts([]);
      this.dropPicture('original');
      this.dropPicture('step');
      this.maskEdges = new Map();
      this.edgeKeys.clear();
      this.heavy = null;
      this.lastRender = null;
      this.lastLive = null;
      this.error = null;
      this.render('full');
    } catch (e) {
      this.setStandIn(null);
      this.fail(e);
    } finally {
      this.working = null;
    }
  }

  /** Remove the crop, the turn, the tilts and the canvas, if any: they belong to the photo. Undo brings them back. */
  private dropCrop(): void {
    if (!this.recipe.crop && !this.recipe.frame && !this.recipe.paper) return;
    delete this.recipe.paper;
    delete this.recipe.crop;
    delete this.recipe.crop_result;
    delete this.recipe.frame;
    this.changed();
  }

  /** A raw's settings belong to the photo they came with, as a crop does (D-98). Undo brings them back. */
  private dropDevelop(): void {
    if (!this.recipe.develop) return;
    delete this.recipe.develop;
    this.changed();
  }

  /** Clear the steps for a new photo, with their groups and the masks, which
   *  were drawn on the last one. The last of the drops, so one undo brings
   *  them all back, onto the new photo. */
  private dropSteps(): void {
    const r = this.recipe;
    if (!r.steps.length && !r.groups?.length && !r.masks?.length && !r.pieces?.length) return;
    this.endWork();
    r.steps = [];
    delete r.groups;
    this.setLists({});
    this.changed();
  }

  // -------------------------------------------------------------------------
  // Recipe edits. `commit: false` is for live slider drags: the preview
  // follows, but history only records the value where the drag ends.

  /**
   * The recipe as the server wants it: enabled steps only, UI fields
   * dropped. Jams' own names only when it is kept (`names`): a render does
   * not need them, so renaming never re-renders.
   */
  dto(names = false, r: RecipeState = $state.snapshot(this.recipe) as RecipeState): RecipeDto {
    return {
      encoding: r.encoding,
      channels: r.channels,
      ...(r.layout ? { layout: r.layout } : {}),
      ...(r.work_size ? { work_size: r.work_size } : {}),
      ...(r.scale_back ? { scale_back: true } : {}),
      ...(r.crop ? { crop: { ...r.crop } } : {}),
      ...(r.crop && r.crop_result ? { crop_result: true } : {}),
      ...(r.frame ? { frame: r.frame } : {}),
      ...(r.paper ? { paper: r.paper } : {}),
      // The depth follows the photo (D-97): a 16-bit TIFF or PNG keeps its
      // precision. Not part of the recipe state, so undo and a loaded
      // setlist cannot set it apart from the photo.
      ...(this.doc?.depth === 16 ? { depth: 16 as const } : {}),
      // A raw's settings, kept from a loaded setlist or project (D-98), or
      // the look it was opened with; other photos have no use for them.
      ...(isRawFormat(this.doc?.format) ? { develop: { ...(r.develop ?? { version: this.doc?.developing }) } } : {}),
      ...(r.pictures && Object.keys(r.pictures).length ? { pictures: { ...r.pictures } } : {}),
      ...(r.sounds && Object.keys(r.sounds).length ? { sounds: { ...r.sounds } } : {}),
      ...listsOf(r),
      ...this.wireGroups(r, names),
    };
  }

  /**
   * The recipe for the picture on the stage: the setlist's, but while a
   * collage's pieces are cut, or a copy is in the air (see `collage`).
   */
  private stageDto(): RecipeDto {
    const r = this.dto();
    // While its pieces are cut, a Collage's copies are out of the way; moving,
    // one in the air is drawn by the stage.
    const uid = this.collage?.id;
    const i = uid && (this.cutting || this.lifted !== null) ? this.recipe.steps.filter((s) => this.runs(s)).findIndex((s) => s.uid === uid) : -1;
    if (i >= 0) {
      const { pieces, order, ...step } = r.steps[i];
      if (this.placing) {
        const had = { pieces, order };
        const { lists, ...left } = withPile(r, had, pileOf(r, had).filter((_, k) => k !== this.lifted));
        r.pieces = lists.pieces;
        if (left.pieces.length) Object.assign(step, left);
      }
      r.steps[i] = step;
    }
    if (this.unframed) this.unframe(r);
    this.withoutAloft(r);
    // The page draws the canvas itself.
    delete r.paper;
    return r;
  }

  /**
   * Something is drawn or placed on a photo whose result is tilted: it lies on
   * the level picture, so the stage shows that, without the tilt or a crop of
   * the tilted result.
   */
  get unframed(): boolean {
    return (this.drawing || !!this.collage || !!this.masking || !!this.thingStep) && tiltsResult(this.recipe.frame);
  }

  /** The canvas round the picture on the stage. Not on a level picture shown for
   *  a tilted one: it was made for the other. */
  get stagePaper(): Paper | undefined {
    return this.unframed ? undefined : this.recipe.paper;
  }

  /** The text or the shape whose jam's card is open, if it runs: it can be moved on
   *  the photo. Not while something else has the fingers. */
  get thingStep(): { uid: string; it: Thing } | undefined {
    if (!this.doc || this.drawing || this.collage || this.masking || this.cropping) return undefined;
    const s = this.recipe.steps.find((s) => (s.text || s.shape) && !!this.opened[s.uid] && this.runs(s));
    return s && { uid: s.uid, it: s.text ? { kind: 'text', ...s.text } : { kind: 'shape', ...s.shape! } };
  }

  setText(uid: string, patch: Partial<Colored>, commit = true): void {
    const step = this.step(uid);
    if (!step?.text) return;
    step.text = { ...step.text, ...patch };
    this.changed(commit);
  }

  /** A text or a shape, as its card or a finger on the photo has it now. */
  setThing(uid: string, it: Thing, commit = true): void {
    const step = this.step(uid);
    if (!step) return;
    const { kind, off: _off, ...rest } = it;
    Object.assign(step, { [kind]: rest });
    // In the air it is not in the picture: nothing to render.
    if (this.aloft !== uid) this.changed(commit);
    else if (commit) this.commit();
  }

  /** The text or shape a finger moves: the pictures are made without it. */
  private aloft = $state<string | null>(null);
  /** The same, until a picture on the stage has it again: the stage draws it. */
  private aloftShown = $state<string | null>(null);

  /** What the stage draws itself, over the photo. */
  get heldStep(): { uid: string; opacity: number } | null {
    const s = this.liveSteps.find((s) => s.uid === this.aloftShown);
    return s ? { uid: s.uid, opacity: this.opacity(s) } : null;
  }

  /**
   * A finger starts to move a text or a shape on the photo, or lets it go. The
   * picture is made once without it and once with it, and not for every move: the
   * steps after it can take longer than a finger waits. One with a mask stays in the
   * picture, as the stage cannot draw it so.
   */
  holdThing(uid: string | null): void {
    if (!this.liftThing(uid)) return;
    this.redraw();
    this.heldUntil = this.revision;
  }

  /** The steps, as the crop screen has them while it is open. */
  private get liveSteps(): StepState[] {
    return this.cropping?.steps ?? this.recipe.steps;
  }

  private liftThing(uid: string | null): boolean {
    const s = this.liveSteps.find((s) => s.uid === uid);
    if (uid === this.aloft || (uid !== null && (!s || s.mask))) return false;
    this.aloft = uid;
    if (uid !== null) this.aloftShown = uid;
    return true;
  }

  /** Nothing is in the air: another photo, another screen. */
  private landThing(): void {
    this.aloft = this.aloftShown = null;
  }

  /** `r` with the thing in the air not to be seen. */
  private withoutAloft(r: RecipeDto): void {
    if (this.aloft === null) return;
    const i = this.liveSteps.filter((s) => this.runs(s)).findIndex((s) => s.uid === this.aloft);
    if (i >= 0 && r.steps[i]) r.steps[i] = { ...r.steps[i], params: { ...r.steps[i].params, [OPACITY_KEY]: '0' } };
  }

  /** The step last picked on the photo, for the list to bring its card up. */
  pickedThing = $state.raw<{ uid: string } | null>(null);

  /**
   * A tap at `q` on the picture, which is `at` large on the stage: the text or shape
   * there is in hand. In the photo its step's card opens; on the canvas, the Canvas
   * tab with it. False when there is none.
   */
  pickThing(q: [number, number], at: { w: number; h: number }): boolean {
    if (!this.doc || this.drawing || this.collage || this.masking || this.cropping) return false;
    const photo = this.photoSize;
    if (!photo) return false;
    const { w, h } = photo;
    const paper = openedPaper($state.snapshot(this.stagePaper) as Paper | undefined);
    const steps = insideOf(this.recipe.steps, (s) => this.runs(s), (s) => stepName(s, this.recipe.steps));
    const view = viewOf(photo, this.unframed ? tiltMatrix(LEVEL, w, h) : mul(tiltMatrix(tiltOf(this.recipe.frame), w, h), invert(tiltMatrix(photoTilt(this.recipe.frame), w, h))!), cropRect(this.stagePlace.crop, w, h), at);
    // While something in the photo is in hand, what the canvas has over it is
    // faint: it comes after everything in the photo.
    const key = (this.canvasFaded ? thingUnder({ paper: openedPaper(undefined), steps }, view, q, at, 14) : null) ?? thingUnder({ paper, steps }, view, q, at, 14);
    if (key === null) return false;
    const step = this.recipe.steps.find((s) => stepKey(s.uid) === key);
    if (!step) {
      void this.startCrop(key);
      return true;
    }
    this.stopEditingSteps();
    if (step.group) delete this.collapsed[step.group];
    if (!this.opened[step.uid]) this.openOnly(step.uid);
    this.pickedThing = { uid: step.uid };
    return true;
  }

  /** Something in the photo is being worked on, so what the canvas has over it
   *  steps aside. */
  get canvasFaded(): boolean {
    return !!this.masking || !!this.drawing || !!this.collage || !!this.thingStep;
  }

  private unframe(r: { crop?: Crop; crop_result?: boolean; frame?: Frame }): void {
    const frame = frameOf(r.frame?.turns ?? 0, LEVEL, false);
    if (frame) r.frame = frame;
    else delete r.frame;
    if (!r.crop_result) return;
    delete r.crop;
    delete r.crop_result;
  }

  /** The crop and frame the stage shows: the recipe's, or see `unframed`. */
  private get stagePlace(): Pick<RecipeState, 'crop' | 'crop_result' | 'work_size' | 'frame'> {
    const { crop, crop_result, work_size, frame } = this.recipe;
    const r = { crop, crop_result, work_size, frame };
    if (this.unframed) this.unframe(r);
    return r;
  }

  /**
   * The steps that run, and the user's groups among them (0.10.0): a
   * group switched off leaves its jams out, as a jam's own switch does,
   * and a group with no jams running is left out. Each step in a group
   * names it by its place in `groups`, from 1. The names go only where
   * names do (`names`); preset groups are UI only.
   */
  private wireGroups(
    r: RecipeState,
    names: boolean,
  ): { steps: WireStep[]; groups?: GroupDto[]; smush?: SmushDto } {
    const mine = new Map(
      (r.groups ?? []).filter((g): g is JamGroup => !groups.isPreset(g)).map((g) => [g.id, g]),
    );
    const out: GroupDto[] = [];
    const number = new Map<string, number>();
    // A smush's kept jams first, numbering groups with the jams below.
    const wire = (list: StepState[]): WireStep[] => {
      const steps: WireStep[] = [];
      for (const { effect, effect_version, seed, name, params, mask, pull, pieces, order, text, shape, enabled, group } of list) {
        const g = group ? mine.get(group) : undefined;
        if (!enabled || g?.off) continue;
        let n: number | undefined;
        if (g) {
          n = number.get(g.id);
          if (n === undefined) {
            out.push({
              ...(names ? { name: g.name } : {}),
              ...(g.opacity !== undefined && g.opacity < 1 ? { opacity: g.opacity } : {}),
              ...(g.mask ? { mask: g.mask } : {}),
            });
            n = out.length;
            number.set(g.id, n);
          }
        }
        steps.push({
          effect,
          ...(effect_version === undefined ? {} : { effect_version }),
          seed,
          ...(names && name ? { name } : {}),
          params,
          ...(mask ? { mask } : {}),
          ...(pull?.length ? { pull } : {}),
          ...(pieces?.length ? { pieces } : {}),
          ...(order?.length ? { order } : {}),
          ...(text ? { text } : {}),
          ...(shape ? { shape } : {}),
          ...(n ? { group: n } : {}),
        });
      }
      return steps;
    };
    const kept = r.smush ? wire(r.smush.jams) : [];
    const steps = wire(r.steps);
    const smush = r.smush && {
      picture: r.smush.picture,
      count: r.smush.count,
      ...(kept.length ? { jams: kept } : {}),
    };
    return { steps, ...(out.length ? { groups: out } : {}), ...(smush ? { smush } : {}) };
  }

  private snapshot(): string {
    return JSON.stringify($state.snapshot(this.recipe));
  }

  /**
   * Call after every recipe mutation. `settle` is how long to wait for
   * more changes before the exact render.
   */
  changed(commit = true, settle = EXACT_IDLE_MS): void {
    this.tidyGroups();
    this.tidyLists();
    this.numberSteps();
    this.revision++;
    this.render('fast', settle);
    if (commit) this.commit();
  }

  /** Number the jams (stepnames.ts), those kept in a smush first. */
  private numberSteps(): void {
    const { smush, steps } = this.recipe;
    const kept = smush?.jams ?? [];
    const all = [...kept, ...steps];
    const numbered = numberSteps(all);
    if (numbered === all) return;
    if (smush && kept.length) smush.jams = numbered.slice(0, kept.length);
    this.recipe.steps = numbered.slice(kept.length);
  }

  /** Record the current recipe in history (no-op if unchanged). */
  commit(): void {
    if (this.masking) this.refreshEdges();
    const snap = this.snapshot();
    this.history.commit(snap);
    this.undoable();
    this.keep(snap);
  }

  /** Keep a history snapshot in the browser, its steps stamped with their versions. */
  private keep(snap: string): void {
    // With no photo open the list is empty, but the jams set aside are
    // still the ones to keep.
    if (!this.doc) return;
    this.noteSaved();
    try {
      storageSet(RECIPE_KEY, JSON.stringify(stamped(JSON.parse(snap) as RecipeState, (e) => this.effect(e))));
    } catch {
      storageSet(RECIPE_KEY, snap);
    }
  }

  undo(): void {
    if (!this.doc) return;
    this.restore(this.history.undo());
  }

  redo(): void {
    if (!this.doc) return;
    this.restore(this.history.redo());
  }

  private restore(snap: string | null): void {
    if (snap === null) return;
    if (this.cropping) this.cropping.steps = null;
    // The marks may differ now: a place in the list (a pin, or a stroke
    // from before brushes) could be another one. A brush keeps its number,
    // so it stays selected (if it is still there, see selectedBrush).
    const sel = this.pullSel;
    if (!(sel && 'brush' in sel && sel.brush > 0)) this.pullSel = null;
    this.recipe = JSON.parse(snap) as RecipeState;
    this.undoable();
    this.keep(snap);
    // Undoing past adding the Collage step ends work on it, and past its
    // first piece, moving.
    if (this.collage) {
      this.lifted = this.held = null;
      if (this.activePiece !== null && !this.outlineOf(this.masking)) this.endMasking();
      const n = this.pile.length;
      if (!this.step(this.collage.id) || (this.placing && !n)) this.endCollage();
      else if (this.placing && (this.activeCopy === null || this.activeCopy >= n)) this.activeCopy = n - 1;
    }
    // Undoing past "Add mask" ends editing; undoing an added component
    // moves the selection to the one before it.
    if (this.masking) {
      const mask = this.maskHolder(this.masking)?.mask;
      const n = mask && (mask.op?.length ?? 0);
      if (n === undefined) this.endMasking();
      else {
        if (this.activeOp !== null && this.activeOp >= n) this.activeOp = n ? n - 1 : null;
        this.selected = this.selected.filter((i) => i < n);
        if (this.activeOp !== null && !this.selected.includes(this.activeOp)) this.selected.push(this.activeOp);
        const op = this.activeMaskOp;
        if (this.penPoint !== null && (op?.shape !== 'path' || this.penPoint >= op.points.length)) this.penPoint = null;
      }
    }
    this.revision++;
    this.render('fast');
    if (this.masking) this.refreshEdges();
  }

  /** The step's label: its own name, or its effect numbered when there are several (echo-0, echo-1). */
  stepName(step: StepState): string {
    return stepName(step, this.recipe.steps);
  }

  /** The effect's label (echo, echo-1), shown in grey beside a jam's own name. */
  effectLabel(step: StepState): string {
    return effectLabel(step, this.recipe.steps);
  }

  /** Give a jam its own name (D-82); blank goes back to the effect's. */
  renameStep(uid: string, name: string): void {
    const s = this.step(uid);
    if (!s) return;
    const clean = name.replace(/\s+/g, ' ').trim().slice(0, MAX_JAM_NAME);
    if ((s.name ?? '') === clean) return;
    if (clean) s.name = clean;
    else delete s.name;
    this.changed();
  }

  /** Just the number part of the label ('' when the effect is there once). */
  stepNumber(step: StepState): string {
    return stepNumber(step, this.recipe.steps);
  }

  step(uid: string): StepState | undefined {
    return this.recipe.steps.find((s) => s.uid === uid);
  }

  addStep(effect: string): void {
    if (!this.doc) return; // nothing to run on
    const uid = newUid();
    this.recipe.steps.push({ uid, effect, seed: randomSeed(), params: {}, enabled: true, ...(effect === 'text' ? { text: this.freshText() } : effect === 'shape' ? { shape: this.freshShape() } : {}) });
    this.openOnly(uid);
    this.changed();
    // A pull does nothing until drawn: straight into pull mode.
    if (effect === 'pull') this.startPulling(uid);
  }

  /** A shape in the middle of what the crop leaves of the photo. */
  private freshShape(): Figure {
    const { w, h } = this.photoSize!;
    const c = this.cropsResult ? undefined : this.recipe.crop;
    return newFigure(w, h, c ? { ...c } : undefined);
  }

  /** Words in the middle of what is left of the photo. */
  private freshText(): Colored {
    const { w, h } = this.photoSize!;
    const c = this.cropsResult ? undefined : this.recipe.crop;
    return { ...newText('Text', w, h, c ? { ...c } : undefined), color: '#ffffff' };
  }

  removeStep(uid: string): void {
    if (this.worksOn(uid)) this.endWork();
    this.recipe.steps = this.recipe.steps.filter((s) => s.uid !== uid);
    this.changed();
  }

  /**
   * Move a step: inside its preset group, or past a neighbouring step or
   * whole group. `commit: false` while dragging; history records the drop.
   * Returns whether it moved.
   */
  moveStep(uid: string, by: -1 | 1, commit = true): boolean {
    const moved = groups.moveStep(this.recipe.steps, uid, by);
    if (!moved) return false;
    this.recipe.steps = moved;
    this.changed(commit);
    return true;
  }

  /** Remove several steps at once (Edit mode). One undo brings them all back. */
  removeSteps(uids: string[]): void {
    const gone = new Set(uids);
    if (uids.some((u) => this.worksOn(u))) this.endWork();
    this.recipe.steps = this.recipe.steps.filter((s) => !gone.has(s.uid));
    this.changed();
  }

  /** Another step like `s`. A Collage's has pieces of its own, on the same
   *  outlines. */
  private twin(s: StepState): StepState {
    const { n: _n, ...orig } = $state.snapshot(s) as StepState;
    // Its mask is shared, so one from an older setlist goes into the list first.
    if (s.mask) this.listedFor(s.uid);
    const step: StepState = { ...orig, ...(s.mask ? { mask: $state.snapshot(s.mask) as Mask } : {}), uid: newUid(), seed: randomSeed() };
    if (!step.pieces) return step;
    const made = copyPieces(this.plainLists(), step);
    this.setLists(made.lists);
    return made.step;
  }

  /** Duplicate several steps, each copy right after its original (Edit mode). */
  duplicateSteps(uids: string[]): void {
    const pick = new Set(uids);
    const out: StepState[] = [];
    for (const s of this.recipe.steps) {
      out.push(s);
      if (!pick.has(s.uid)) continue;
      out.push(this.twin(s));
    }
    this.recipe.steps = out;
    this.changed();
  }

  canMoveStep(uid: string, by: -1 | 1): boolean {
    return groups.moveStep(this.recipe.steps, uid, by) !== null;
  }

  duplicateStep(uid: string): void {
    const i = this.recipe.steps.findIndex((s) => s.uid === uid);
    if (i < 0) return;
    this.recipe.steps.splice(i + 1, 0, this.twin(this.recipe.steps[i]));
    this.changed();
  }

  toggleStep(uid: string): void {
    const s = this.step(uid);
    if (!s) return;
    s.enabled = !s.enabled;
    // Switched off, there is no collage to work on.
    if (!s.enabled && this.collage?.id === uid) this.endCollage();
    this.changed(true, DISCRETE_IDLE_MS);
  }

  reroll(uid: string): void {
    const s = this.step(uid);
    if (!s) return;
    s.seed = randomSeed();
    this.changed();
  }

  /**
   * New seeds for these steps (all of them by default), and say how many
   * changed: the dice in Edit mode has no label to explain it. Only steps
   * where the seed matters, so the others keep their seeds (and the recipe
   * does not change for nothing).
   */
  rerollSteps(uids?: string[]): void {
    const steps = this.recipe.steps.filter((s) => (!uids || uids.includes(s.uid)) && this.seeded(s));
    if (!steps.length) {
      this.flash('Nothing random to re-roll in these jams');
      return;
    }
    for (const s of steps) s.seed = randomSeed();
    this.changed();
    this.flash(`New seeds for ${steps.length === 1 ? '1 jam' : `${steps.length} jams`}: the same settings, landing elsewhere`);
  }

  /** Whether any of these steps (all by default) has something random. */
  anySeededIn(uids?: string[]): boolean {
    return this.recipe.steps.some((s) => (!uids || uids.includes(s.uid)) && this.seeded(s));
  }

  setSeed(uid: string, seed: string): void {
    const s = this.step(uid);
    if (!s || !/^\d+$/.test(seed.trim())) return;
    s.seed = seed.trim();
    this.changed();
  }

  /** Set a parameter; `null` (or the default value) removes the override. */
  setParam(uid: string, name: string, value: string | null, commit = true): void {
    const s = this.step(uid);
    if (!s) return;
    const spec = this.effect(s.effect)?.params.find((p) => p.name === name);
    if (value === null || value.trim() === '' || value.trim() === spec?.default) {
      delete s.params[name];
    } else {
      s.params[name] = value.trim();
    }
    this.changed(commit);
  }

  /**
   * Set several settings of a step alike, as one change (Hue and
   * saturation's colors edited together).
   */
  setParams(uid: string, names: string[], value: string | null, commit = true): void {
    const s = this.step(uid);
    if (!s) return;
    const specs = this.effect(s.effect)?.params ?? [];
    for (const name of names) {
      const spec = specs.find((p) => p.name === name);
      if (value === null || value.trim() === '' || value.trim() === spec?.default) {
        delete s.params[name];
      } else {
        s.params[name] = value.trim();
      }
    }
    this.changed(commit);
  }

  /**
   * Show one setting at its default while its name is held, without
   * touching the history: the picture renders as for any change, and
   * letting go puts the value back. Back is instant once the picture had
   * settled, as the exact render of the value is remembered. A setting
   * already at its default has nothing to show.
   */
  peekDefault(uid: string, name: string): void {
    this.endPeek();
    const s = this.step(uid);
    const value = s?.params[name];
    if (!s || value === undefined) return;
    this.peek = { uid, name, value };
    delete s.params[name];
    this.changed(false);
  }

  /** Let go of a peek: the setting's own value again. */
  endPeek(): void {
    const p = this.peek;
    if (!p) return;
    this.peek = null;
    // The step may have gone meanwhile (undo from the keyboard).
    const s = this.step(p.uid);
    if (!s || s.params[p.name] !== undefined) return;
    s.params[p.name] = p.value;
    this.changed(false);
  }

  /** New settings for a step's own parameters; see shake.ts. */
  shake(uid: string): void {
    const s = this.step(uid);
    const info = s && this.effect(s.effect);
    if (!s || !info) return;
    s.params = { ...s.params, ...shakeParams(info, Math.random) };
    this.changed();
  }

  setEncoding(encoding: string): void {
    this.recipe.encoding = encoding;
    this.changed();
  }

  /** The setlist's pixel layout (0.10.0); normal is written as none. */
  setLayout(layout: string): void {
    if (layout === 'normal') delete this.recipe.layout;
    else this.recipe.layout = layout;
    this.changed();
  }

  /** Override a step's pixel layout (null follows the recipe). */
  setStepLayout(uid: string, layout: string | null): void {
    this.setParam(uid, LAYOUT_KEY, layout);
  }

  setChannels(channels: Channels): void {
    this.recipe.channels = channels;
    this.changed();
  }

  /** Override a step's encoding (null follows the recipe). */
  setStepEncoding(uid: string, encoding: string | null): void {
    this.setParam(uid, ENCODING_KEY, encoding);
  }

  /** Override a step's channels (null follows the recipe). */
  setStepChannels(uid: string, channels: Channels | null): void {
    this.setParam(uid, CHANNELS_KEY, channels === null ? null : String(channels));
  }

  /** A step's opacity, 0..1 (1 unless set). */
  opacity(step: StepState): number {
    const v = Number(step.params[OPACITY_KEY]);
    return Number.isFinite(v) && v >= 0 && v <= 1 ? v : 1;
  }

  /** Set a step's opacity; 1 removes the key. */
  setOpacity(uid: string, value: number, commit = true): void {
    const v = Math.round(Math.min(1, Math.max(0, value)) * 100) / 100;
    this.setParam(uid, OPACITY_KEY, v >= 1 ? null : String(v), commit);
  }

  // -------------------------------------------------------------------------
  // Masks. A mask is a stack of components; each stroke, each finished
  // handle drag and each added component is one history entry.

  // -------------------------------------------------------------------------
  // Collage (0.12.0): a jam's pieces are outlines, each one of the setlist's
  // named masks, and copies of what they hold, in one pile. Cutting, a piece's
  // outline is drawn with the mask tools (its id is `outlineId`), with the
  // copies left out of the picture; moving, the copies are placed. rx-ui's
  // CollageCard and CollageStage do both, and this is their host. Everything
  // lies on the whole photo, as masks do. (photoRx's store has the same.)

  /** The Collage step being worked on, and how. */
  collage = $state.raw<{ id: string; mode: CollageMode } | null>(null);
  /** The copy in hand, by its place in the pile. */
  activeCopy = $state<number | null>(null);
  /** The copy the stage draws itself, for a finger has hold of it, or the
   *  picture with it has not come yet. */
  held = $state<number | null>(null);
  /** The copy left out of the picture. */
  private lifted = $state<number | null>(null);
  /** The first revision with the held copy put down. */
  private heldUntil = 0;
  /**
   * Its pieces cut out of the picture as it reaches the step, in the step's
   * order. `key` says what each was made of, and `wants` what it should be:
   * until they agree, it is the one before. `long` is how large it was asked
   * for (`cutLong`).
   */
  private cuts = $state.raw<{ wants: string; key: string; long?: number; cut: Cutout | 'empty' | null; photo?: { w: number; h: number } }[]>([]);
  /** The step they are of. */
  private cutsOf: string | null = null;
  private cutQueue = new LatestOnly(() => this.idle());

  /** The long edge of the photo the cuts are made for. Cutting shows them as
   *  tiles and outlines only, and asks again at every change: small ones. To
   *  be moved, as sharp as the screen shows the photo at fit. */
  private get cutLong(): number {
    const { w, h } = this.target('full');
    return this.cutting ? 480 : Math.max(480, w, h);
  }

  get placing(): boolean {
    return this.collage?.mode === 'move';
  }
  get cutting(): boolean {
    return this.collage?.mode === 'cut';
  }

  /** The outline `id` names: a mask in the setlist's list. */
  private outlineOf(id: string | null): ListedMask | undefined {
    const of = outlined(id);
    const n = of ? this.step(of.uid)?.pieces?.[of.i] : undefined;
    const p = n ? this.recipe.pieces?.[n - 1] : undefined;
    return p && this.recipe.masks?.[p.mask - 1];
  }

  /** Whether the step has a piece to move: one with anything drawn in it. */
  hasPieces(uid: string): boolean {
    return !!this.step(uid)?.pieces?.some((_, i) => this.outlineOf(outlineId(uid, i))?.op?.some(drawn));
  }

  /**
   * The step `collagePieces` and `pile` are of: the one being worked on, or one
   * whose card is open, which shows its copies before a key is pressed. Not one
   * switched off, as nothing reaches it to be cut.
   */
  get collageCard(): string | null {
    const open = () => this.recipe.steps.find((s) => s.effect === 'collage' && s.pieces?.length && this.opened[s.uid] && this.runs(s));
    return this.collage?.id ?? open()?.uid ?? null;
  }

  /** Its pieces. */
  get collagePieces(): PieceShown[] {
    const step = this.collageCard ? this.step(this.collageCard) : undefined;
    return (step?.pieces ?? []).flatMap((n, i) => {
      const p = this.recipe.pieces?.[n - 1];
      return p ? [{ n, center: p.center, cut: this.cuts[i]?.cut ?? null }] : [];
    });
  }

  /** Their copies as they lie. */
  get pile(): Placed[] {
    const step = this.collageCard ? this.step(this.collageCard) : undefined;
    return step ? pileOf(this.recipe, step) : [];
  }

  /** The piece whose outline is being drawn. */
  get activePiece(): number | null {
    return outlined(this.masking)?.i ?? null;
  }

  private setLists({ masks, pieces }: Lists): void {
    if (masks?.length) this.recipe.masks = masks;
    else delete this.recipe.masks;
    if (pieces?.length) this.recipe.pieces = pieces;
    else delete this.recipe.pieces;
  }

  /** The setlist's named masks and pieces, for the mask tools. */
  get maskLists(): Lists {
    return listsOf(this.recipe);
  }

  /** The lists as plain data, to change. */
  private plainLists(): Lists {
    return listsOf($state.snapshot(this.recipe) as RecipeState);
  }

  /** What may use them: the jams, a smush's kept ones and those switched off
   *  included, and the user's groups. */
  get maskUsers(): (StepState | JamGroup)[] {
    const r = this.recipe;
    return [...(r.smush?.jams ?? []), ...r.steps, ...(r.groups ?? []).filter((g): g is JamGroup => !groups.isPreset(g))];
  }

  private maskUse(n: number): { steps: number; any: boolean } {
    return useOf(n, this.maskUsers, this.maskLists);
  }

  /** Take out the pieces nothing uses any more (their steps are gone). */
  private tidyLists(): void {
    const r = this.recipe;
    if (!r.masks?.length && !r.pieces?.length) return;
    const kept = r.smush?.jams ?? [];
    const presets = (r.groups ?? []).filter(groups.isPreset);
    const mine = (r.groups ?? []).filter((g): g is JamGroup => !groups.isPreset(g));
    // What a mask was when it was opened may come back (splitMask): what it
    // names stays, and keeps its right number.
    const was = [{ mask: this.maskWas }, ...this.maskBack.map((b) => ({ mask: b.was }))].map((w) => ({ mask: w.mask ?? undefined }));
    const users: (StepState | JamGroup | { mask?: Mask })[] = [...kept, ...r.steps, ...mine, ...was];
    const after = dropUnused(listsOf(r), users);
    if (after.users === users) return;
    this.setLists(after.lists);
    // The masks being edited may have other numbers now.
    const now = (id: string) => (listed(id) ? listedId(after.number(listed(id))) : id);
    if (this.masking) this.masking = now(this.masking);
    this.maskNew = after.number(this.maskNew);
    const then = after.users.slice(-was.length).map((w) => w.mask ?? null);
    this.maskWas = then[0];
    this.maskBack = this.maskBack.map((b, i) => ({ ...b, id: now(b.id), was: then[i + 1] }));
    const steps = after.users.slice(0, kept.length + r.steps.length) as StepState[];
    if (r.smush) r.smush.jams = steps.slice(0, kept.length);
    r.steps = steps.slice(kept.length);
    if (mine.length) r.groups = [...presets, ...(after.users.slice(steps.length, steps.length + mine.length) as JamGroup[])];
  }

  /** Working on a step on the stage needs its card open, and it and its group on. */
  private switchOn(uid: string): void {
    if (!this.opened[uid]) this.openOnly(uid);
    const s = this.step(uid);
    if (!s || this.runs(s)) return;
    s.enabled = true;
    const g = s.group ? this.jamGroup(s.group) : undefined;
    if (g?.off) delete g.off;
    this.changed();
  }

  /** Whether jam `uid` is being worked on, on the photo. */
  private worksOn(uid: string): boolean {
    return [this.masking, this.maskFrom, this.pulling, this.collage?.id].includes(uid);
  }

  /** End that work (the jam goes). */
  private endWork(): void {
    this.nameMask();
    this.endCollage();
    this.endMasking();
    this.stopPulling();
  }

  startCollage(uid: string, mode: CollageMode): void {
    if (!this.doc || !this.step(uid) || this.cropping) return;
    this.switchOn(uid);
    if (this.collage?.id === uid) this.dropUndrawn();
    if (mode === 'move' && !this.hasPieces(uid)) return this.endCollage();
    this.endMasking();
    this.stopPulling();
    this.stopEditingSteps();
    this.collage = { id: uid, mode };
    this.lifted = this.held = null;
    this.fullView = false;
    const n = this.pile.length;
    this.activeCopy = mode === 'move' && n ? n - 1 : null;
    // Cutting leaves the copies out of the picture.
    this.redraw();
    if (mode === 'cut') {
      if (!this.tool.show) this.setTool({ show: true });
      const last = this.collagePieces.length - 1;
      if (last >= 0) this.pickPiece(last);
    }
  }

  /** Done with either mode: only a key, or a copy's tile, turns one on. */
  stopCollage(): void {
    this.endCollage();
  }

  /** Back to the steps. */
  private endCollage(): void {
    if (!this.collage) return;
    if (this.cutting) this.dropUndrawn();
    const aside = this.cutting || this.lifted !== null;
    if (outlined(this.masking)) this.endMasking();
    this.collage = null;
    this.activeCopy = null;
    this.lifted = this.held = null;
    this.refreshCuts();
    if (aside) this.redraw();
  }

  /** Draw piece `i`'s outline. */
  pickPiece(i: number): void {
    const uid = this.collage?.id;
    if (!uid || !this.cutting || this.activePiece === i) return;
    const n = this.dropUndrawn(i);
    if (this.collagePieces[n]) this.startMasking(outlineId(uid, n));
  }

  /** A new piece, of one part. */
  cutPiece(shape: Start): void {
    // The first part of its own mask, however many pieces there are.
    this.newPiece([this.newPart(shape, 0)]);
  }

  /** A new piece, of the mask parts copied last. */
  pastePiece(): void {
    if (this.maskClipboard.length) this.newPiece($state.snapshot(this.maskClipboard) as MaskOp[]);
  }

  private newPiece(op: MaskOp[]): void {
    const uid = this.collage?.id;
    if (!uid || !this.cutting) return;
    this.dropUndrawn();
    const step = this.step(uid)!;
    const { lists, piece } = addPiece(this.plainLists(), this.stepName(step), op);
    if (lists.masks?.length === 1 && !this.tool.list) this.setTool({ list: true });
    this.setLists(lists);
    // Its copy is in no order yet, so it lies on top.
    step.pieces = [...(step.pieces ?? []), piece];
    this.changed();
    this.startMasking(outlineId(uid, step.pieces.length - 1), 0);
  }

  /**
   * Take out the pieces nothing was drawn in (a brush never used, a pen path
   * never closed), and say what place `i` is in after.
   */
  private dropUndrawn(i = 0): number {
    const step = this.collage ? this.step(this.collage.id) : undefined;
    if (!step?.pieces || !this.cutting) return i;
    const empty = step.pieces.map((_, k) => !this.outlineOf(outlineId(step.uid, k))?.op?.some(drawn));
    if (!empty.includes(true)) return i;
    this.dropPieces(step, empty);
    this.changed();
    return i - empty.slice(0, i).filter(Boolean).length;
  }

  /** Take pieces out of a step, their outlines too where nothing else uses them. */
  private dropPieces(step: StepState, gone: boolean[]): void {
    const at = outlined(this.masking);
    if (at?.uid === step.uid) this.endMasking();
    const numbers = (step.pieces ?? []).filter((_, k) => gone[k]);
    this.setCuts(this.cuts.filter((_, k) => !gone[k]));
    this.putPile(step, pileOf(this.recipe, step).filter((c) => !numbers.includes(c.piece)), numbers);
  }

  setPile(pile: Placed[], commit = true): void {
    const step = this.collage ? this.step(this.collage.id) : undefined;
    if (!step) return;
    const gone = (step.pieces ?? []).map((n) => !pile.some((c) => c.piece === n));
    if (gone.includes(true)) {
      const numbers = (step.pieces ?? []).filter((_, k) => gone[k]);
      this.setCuts(this.cuts.filter((_, k) => !gone[k]));
      this.putPile(step, pile, numbers);
    } else this.putPile(step, pile);
    // The copy in the air is not in the picture: nothing to render.
    if (commit || this.lifted === null) this.changed(commit);
    // The last copy gone, there is nothing to move.
    if (!step.pieces?.length && this.placing) this.endCollage();
  }

  /** A step's copies as `pile` has them; `gone`, the pieces it lets go. */
  private putPile(step: StepState, pile: Placed[], gone: number[] = []): void {
    const { lists, pieces, order } = withPile(this.plainLists(), $state.snapshot(step) as StepState, pile);
    // Emptied, an outline nothing uses is taken out with its piece. Another
    // piece may be on it, and any mask may name it or the piece.
    const r = this.recipe;
    const users = [...r.steps, ...(r.smush?.jams ?? []), ...(r.groups ?? []).filter((g): g is JamGroup => !groups.isPreset(g))];
    const ops = [...users.map((u) => u.mask), ...(lists.masks ?? [])].flatMap((m) => m?.op ?? []);
    const named = new Set(ops.flatMap((o) => (o.shape === 'piece' ? [o.piece] : [])));
    const used = new Set([
      ...ops.flatMap((o) => (o.shape === 'mask' ? [o.mask] : [])),
      ...(lists.pieces ?? []).flatMap((p, i) => (gone.includes(i + 1) && !named.has(i + 1) ? [] : [p.mask])),
    ]);
    for (const n of gone) {
      const mask = lists.pieces?.[n - 1]?.mask;
      if (mask && !used.has(mask) && lists.masks?.[mask - 1]) lists.masks[mask - 1].op = [];
    }
    this.setLists(lists);
    if (pieces.length) step.pieces = pieces;
    else delete step.pieces;
    if (order) step.order = order;
    else delete step.order;
  }

  holdCopy(n: number | null): void {
    if (n === null && this.lifted === null) return;
    this.lifted = n;
    if (n !== null) this.held = n;
    this.redraw();
    this.heldUntil = this.revision;
  }

  /** The stage lets a copy go once the pictures on it have it. */
  private settleHeld(): void {
    if (this.imageRevision < this.heldUntil) return;
    if (this.zoomed && this.crop && this.crop.rev < this.heldUntil) return;
    if (this.lifted === null) this.held = null;
    if (this.aloft === null && !this.cropping) this.aloftShown = null;
  }

  /** What the stage shows changed, and the recipe did not. */
  redraw(): void {
    this.revision++;
    this.render('fast');
  }

  private setCuts(next: typeof this.cuts): void {
    const urls = (list: typeof this.cuts) => list.flatMap(({ cut }) => (cut && cut !== 'empty' ? [cut.url] : []));
    const kept = new Set(urls(next));
    for (const url of new Set(urls(this.cuts))) if (!kept.has(url)) URL.revokeObjectURL(url);
    this.cuts = next;
  }

  /** Fetch the pieces of `collageCard`, each when its outline or a step before
   *  it changed; the copies do not matter. With no such card they go. */
  private refreshCuts(): void {
    const doc = this.doc;
    const uid = this.collageCard;
    const mine = uid ? this.step(uid)?.pieces : undefined;
    if (this.cuts.length && (!doc || !mine || this.cutsOf !== uid)) this.setCuts([]);
    this.cutsOf = uid;
    if (!doc || !uid || !mine) return;
    const index = this.recipe.steps.filter((s) => this.runs(s)).findIndex((s) => s.uid === uid);
    if (index < 0) return;
    const recipe = this.dto();
    const { w, h } = this.target('full');
    const { masks = [], pieces = [], ...whole } = recipe;
    // What every piece is made of: the steps before, and what their masks use.
    const own = new Set(mine.map((n) => pieces[n - 1]?.mask));
    const base = JSON.stringify([
      doc.id,
      w,
      h,
      { ...whole, steps: recipe.steps.slice(0, index) },
      masks.filter((_, i) => !own.has(i + 1)),
      pieces.filter((_, i) => !mine.includes(i + 1)),
    ]);
    const had = this.cuts;
    this.setCuts(
      mine.map((n, i) => {
        const wants = `${base}${JSON.stringify(masks[pieces[n - 1]?.mask - 1]?.op ?? null)}`;
        return { ...(had.find((c) => c.key === wants) ?? had[i] ?? { key: '', cut: null }), wants };
      }),
    );
    this.centerPieces();
    const long = this.cutLong;
    // One already larger than asked for will do.
    const ready = (c: (typeof this.cuts)[number]) => c.key === c.wants && (c.cut === 'empty' || (c.long ?? 0) >= long);
    if (this.cuts.every(ready)) return;
    this.busy = true;
    this.cutQueue.request(async () => {
      for (const [i, c] of this.cuts.entries()) {
        if (ready(c)) continue;
        const { wants } = c;
        const current = () => this.doc?.id === doc.id && this.cutsOf === uid && this.cuts.some((c) => c.wants === wants);
        if (!current()) return;
        try {
          const got = await api.cutout(doc.id, recipe, index, mine[i], w, h, long);
          let made: { cut: Cutout | 'empty'; photo?: { w: number; h: number } } = { cut: 'empty' };
          if (got) {
            const url = URL.createObjectURL(got.blob);
            const img = new Image();
            img.src = url;
            await img.decode();
            if (!current()) return URL.revokeObjectURL(url);
            const [x, y, w, h] = got.place;
            made = { cut: { url, x, y, w, h }, photo: this.photoSize ?? undefined };
          }
          this.setCuts(this.cuts.map((c) => (c.wants === wants ? { ...made, wants, key: wants, long } : c)));
          this.centerPieces();
        } catch (e) {
          // A picture too heavy to cut live is not worth an error banner.
          if (current() && !(e instanceof ApiError && e.status === 503)) this.fail(e);
          return;
        }
      }
    });
  }

  /** What copies turn about is the middle of their piece. When a new outline
   *  moves it, the copies stay where they lie; one still in its place does. */
  private centerPieces(): void {
    // Opening a card changes nothing: this waits for a key.
    if (!this.collage) return;
    const step = this.step(this.collage.id);
    let any = false;
    for (const [i, { cut, photo, key, wants }] of this.cuts.entries()) {
      const p = this.recipe.pieces?.[(step?.pieces?.[i] ?? 0) - 1];
      if (!p || !cut || cut === 'empty' || !photo || key !== wants) continue;
      const center: [number, number] = [roundCoord(cut.x + cut.w / 2), roundCoord(cut.y + cut.h / 2)];
      if (center[0] === p.center[0] && center[1] === p.center[1]) continue;
      const copies = $state.snapshot(p.copy ?? []) as CopyOf[];
      p.copy = copies.map((c) => tidyCopy(recentered(c, p.center, center, photo)));
      p.center = center;
      any = true;
    }
    // In history with what comes next: nothing to see here.
    if (any) this.changed(false);
  }

  /** A new part, beside `others`: laid out on the canvas you see, then kept as
   *  shares of the photo. */
  private newPart(start: Start, others: number): MaskOp {
    const c = this.stageSize;
    const made = newComponent(start, c ? c.w / c.h : 1, others);
    const f = this.maskFrame;
    if (start === 'brush') this.setTool({ tool: 'paint' });
    return f ? toPhoto(made, f) : made;
  }

  // The list of masks (rx-ui's Masks): one there is edited as a step's is, its
  // id its number (`listedId`), and Done goes back to where it was opened from.

  /** The masks to go back to, the last one first to come. */
  private maskBack: { id: string; index: number | null; from: string | null; was: Mask | null }[] = [];

  /** Put new parts in a mask, and take up part `index`. */
  private putMask(uid: string, m: Mask, next: Mask, index: number): void {
    m.op = next.op ?? [];
    if (next.invert) m.invert = true;
    else delete m.invert;
    if (this.masking === uid) {
      this.activeOp = index;
      this.selected = [index];
      this.resetPen();
    }
    this.changed();
    this.refreshEdges();
  }

  /** What a step's or a group's mask is called: by it, at first. */
  private ownerName(uid: string): string {
    const step = this.step(uid);
    return step ? this.stepName(step) : (this.jamGroup(uid)?.name ?? 'Mask');
  }

  /**
   * The number of the mask step or group `uid` has in the list, 0 for none. One
   * of its own, from an older edit, joins the list here.
   */
  private listedFor(uid: string): number {
    const m = this.maskHolder(uid)?.mask;
    if (!m?.op?.length || listed(uid) || outlined(uid)) return 0;
    const number = listedAs(m);
    if (number) return number;
    const saved = saveMask(this.plainLists(), $state.snapshot(m) as Mask, this.ownerName(uid));
    this.setLists(saved.lists);
    m.op = saved.mask.op;
    delete m.invert;
    return saved.number;
  }

  /** A new mask in the list, for step or group `uid` if there is one, open. */
  private makeMask(op: MaskOp[], uid: string | null): void {
    const masks = this.plainLists().masks ?? [];
    // The first one brings the card out.
    if (!masks.length && !this.tool.list) this.setTool({ list: true });
    this.recipe.masks = [...masks, { name: freeName(uid ? this.ownerName(uid) : 'Mask', masks), op }];
    const number = masks.length + 1;
    const holder = uid ? this.maskHolder(uid) : undefined;
    if (holder) holder.mask = { op: [{ shape: 'mask', mode: 'add', mask: number }] };
    this.changed();
    this.openListed(number, uid, 0);
    if (!op.some(drawn)) this.maskNew = number;
  }

  /** Open a mask of the list, for the step or group whose card asked. */
  private openListed(number: number, from: string | null, index?: number): void {
    this.startMasking(listedId(number), index);
    if (this.masking === listedId(number)) this.maskFrom = from;
  }

  /** The names of the steps and groups that show mask `number`. */
  private maskOn(number: number): string[] {
    return usersOf(number, this.maskUsers, this.maskLists).map((u) => ('effect' in u ? this.stepName(u) : u.name));
  }

  /** Masks is on show: by the choice kept on this device, or, on a photo that
   *  has no mask yet, since its key was pressed. */
  get maskListOpen(): boolean {
    return this.recipe.masks?.some((m) => m.op?.length) ? this.tool.list : this.maskListAsked;
  }
  private maskListAsked = $state(false);

  toggleMaskList(): void {
    const open = !this.maskListOpen;
    this.maskListAsked = open;
    this.setTool({ list: open });
  }

  unlinkMask(uid: string, index: number): void {
    const m = this.maskHolder(uid)?.mask;
    if (!m) return;
    const { lists, mask, number } = unlinkMask(this.plainLists(), $state.snapshot(m) as Mask, index);
    this.setLists(lists);
    this.putMask(uid, m, mask, index);
    // As one part among others, it cannot be taken apart.
    if (number) this.flash(`It has a mask of its own now: ${lists.masks![number - 1].name}`);
  }

  /** Take the mask off a step or a group; `forGood`, out of the list too, if
   *  nothing else uses it. */
  takeOffMask(uid: string, forGood = false): void {
    const s = this.maskHolder(uid);
    if (!s?.mask) return;
    const number = listedAs(s.mask);
    if (this.masking === uid || this.maskFrom === uid) this.endMasking();
    // Gone already, if nothing was drawn in it.
    if (!s.mask) return;
    delete s.mask;
    if (forGood && number && !this.maskUse(number).any) this.recipe.masks![number - 1].op = [];
    this.changed();
  }

  /** The mask open here as another one, under the name typed, for the step it
   *  was opened from alone. What was changed since it was opened goes with it:
   *  the one the others use is again as it was. */
  splitMask(): void {
    const number = listed(this.masking);
    const holder = this.maskFrom ? this.maskHolder(this.maskFrom) : undefined;
    const masks = this.plainLists().masks ?? [];
    const was = masks[number - 1];
    const name = this.maskDraft?.trim();
    if (!was || !holder?.mask || !name || listedAs(holder.mask) !== number) return;
    this.maskDraft = null;
    const kept = masks.map((m, i) => (i === number - 1 && this.maskWas ? { ...this.maskWas, name: m.name } : m));
    this.recipe.masks = [...kept, { ...was, name: freeName(name, masks) }];
    holder.mask = { ...holder.mask, op: [{ shape: 'mask', mode: 'add', mask: masks.length + 1 }] };
    this.masking = listedId(masks.length + 1);
    this.keepMask(this.masking);
    this.changed();
  }

  /** Remember mask `uid` as it is now, if it is one of the list's. */
  private keepMask(uid: string | null): void {
    const m = listed(uid) ? this.recipe.masks?.[listed(uid) - 1] : undefined;
    this.maskWas = m ? ($state.snapshot(m) as Mask) : null;
  }

  /** Give the mask open here the name typed for it, if one is being typed. */
  private nameMask(): void {
    const name = this.maskDraft;
    if (name === null) return;
    this.maskDraft = null;
    this.renameMask(listed(this.masking), name);
  }

  editMask(number: number): void {
    const from = this.masking && this.masking !== listedId(number) ? { id: this.masking, index: this.activeOp, from: this.maskFrom, was: this.maskWas } : null;
    const back = from ? [...this.maskBack, from] : [];
    if (!this.recipe.masks?.[number - 1]) return;
    this.openListed(number, null);
    this.maskBack = back;
  }

  newMask(start: Start): void {
    this.makeMask([this.newPart(start, 0)], null);
  }

  renameMask(number: number, name: string): void {
    const m = this.recipe.masks?.[number - 1];
    const text = name.trim();
    if (!m || !text || text === m.name) return;
    m.name = freeName(text, this.recipe.masks?.filter((o) => o !== m));
    if (listed(this.masking) === number) this.keepMask(this.masking);
    this.changed();
  }

  /** Take a mask out of the list, if nothing uses it. */
  removeMask(number: number): void {
    const m = this.recipe.masks?.[number - 1];
    if (!m || this.maskUse(number).any) return;
    // Emptied and unused, it goes with the next change (tidyLists).
    m.op = [];
    if (listed(this.masking) === number) this.stopMasking();
    else this.changed();
  }

  /** `uid` is a step or a group, which has its mask in the list. */
  private holdsOwn(uid: string): boolean {
    return !listed(uid) && !outlined(uid);
  }

  /**
   * Add a component to a step's mask (creating the mask if needed), make
   * it the active one and start editing.
   */
  addComponent(uid: string, shape: Start): void {
    const s = this.maskHolder(uid);
    if (!s) return;
    if (this.holdsOwn(uid)) {
      if (!s.mask?.op?.length) {
        if (typeof shape === 'string' || shape.shape !== 'mask') return this.makeMask([this.newPart(shape, 0)], uid);
        // One the photo has: that is all there is to do.
        s.mask = { op: [this.newPart(shape, 0)] };
        return this.changed();
      }
      const number = this.listedFor(uid);
      if (number) {
        this.openListed(number, uid);
        return this.addComponent(listedId(number), shape);
      }
    }
    s.mask ??= emptyMask();
    const ops = s.mask.op ?? [];
    const { ops: next, index } = insertOp(ops, this.newPart(shape, ops.length));
    s.mask.op = next;
    this.changed();
    if (this.masking === uid) this.selectComponent(uid, index);
    else this.startMasking(uid, index);
  }

  /** Make a component the active one, and the only one selected. */
  selectComponent(uid: string, index: number): void {
    // On a step's card the parts are its mask's: that is what opens.
    const had = this.holdsOwn(uid) ? listedAs(this.maskHolder(uid)?.mask) : 0;
    const number = had || (this.masking === uid ? 0 : this.holdsOwn(uid) ? this.listedFor(uid) : 0);
    if (number) {
      if (!had) this.changed();
      return this.openListed(number, uid, had ? undefined : index);
    }
    if (this.masking !== uid) this.startMasking(uid, index);
    else {
      this.activeOp = index;
      this.selected = [index];
      this.resetPen();
    }
  }

  /** The component being edited, if any. */
  get activeMaskOp(): MaskOp | null {
    if (this.activeOp === null) return null;
    return this.maskTarget?.mask?.op?.[this.activeOp] ?? null;
  }

  /** A newly active path with too few points to enclose anything carries on
   *  being drawn (a loop is drawn whole); a color range starts on its first. */
  private resetPen(): void {
    const op = this.activeMaskOp;
    this.penPoint = null;
    this.penPlacing = op?.shape === 'path' && !op.loop && op.points.length < 3;
    this.colorPin = op?.shape === 'color' && op.color?.length ? 0 : null;
  }

  /** Stop adding points to the path being drawn. */
  finishPen(): void {
    this.penPlacing = false;
  }

  /** Change the active path's points (a drag, or a point added). */
  setPenPoints(points: number[][], commit = true): void {
    if (!this.masking || this.activeOp === null || this.activeMaskOp?.shape !== 'path') return;
    this.updateMaskOp(this.masking, this.activeOp, { points }, commit);
  }

  /** Remove the picked point from the active path. */
  removePenPoint(): void {
    const op = this.activeMaskOp;
    const i = this.penPoint;
    if (op?.shape !== 'path' || i === null || !op.points[i]) return;
    this.setPenPoints(op.points.filter((_, k) => k !== i));
    this.penPoint = null;
  }

  /** Switch the picked point between a corner and a smooth point. */
  togglePenSmooth(): void {
    const op = this.activeMaskOp;
    const i = this.penPoint;
    if (op?.shape !== 'path' || i === null || !op.points[i] || !this.doc) return;
    // Handles are laid out in the photo's own proportions (masks are
    // shares of the whole photo, D-52).
    const { w, h } = this.photoSize!;
    this.setPenPoints(toggleSmooth($state.snapshot(op.points) as number[][], i, w, h));
  }

  /**
   * Add a component to the selection, or take it out (long press, or
   * shift / cmd / ctrl click). The active one stays put unless it is the
   * one taken out.
   */
  toggleSelected(uid: string, index: number): void {
    if (this.masking !== uid) return this.startMasking(uid, index);
    if (!this.selected.includes(index)) {
      this.selected = [...this.selected, index].sort((a, b) => a - b);
      this.activeOp ??= index;
      return;
    }
    this.selected = this.selected.filter((i) => i !== index);
    if (this.activeOp === index) {
      this.activeOp = this.selected.at(-1) ?? null;
      this.resetPen();
    }
  }

  /** The components that copy, cut and the sliders act on. */
  private targets(uid: string): number[] {
    const n = this.maskHolder(uid)?.mask?.op?.length ?? 0;
    if (this.masking !== uid) return [];
    return this.selected.filter((i) => i < n);
  }

  /** Set opacity, grow, refine or feather on every selected component. */
  setOpsBlend(uid: string, patch: { opacity?: number; grow?: number; feather?: number; refine?: number }, commit = true): void {
    const ops = this.maskHolder(uid)?.mask?.op;
    if (!ops) return;
    for (const i of this.targets(uid)) {
      const op = ops[i];
      // Defaults are left out, so recipes stay short.
      if (patch.opacity !== undefined) {
        if (patch.opacity >= 1) delete op.opacity;
        else op.opacity = patch.opacity;
      }
      if (patch.grow !== undefined) {
        if (patch.grow === 0) delete op.grow;
        else op.grow = patch.grow;
      }
      if (patch.feather !== undefined) {
        if (patch.feather <= 0) delete op.feather;
        else op.feather = patch.feather;
      }
      if (patch.refine !== undefined) {
        if (patch.refine <= 0) delete op.refine;
        else op.refine = patch.refine;
      }
    }
    this.changed(commit);
    if (patch.opacity === undefined) this.refreshEdges();
  }

  /** Copy the selected components (or, when not editing, the whole mask). */
  copyMaskOps(uid: string): void {
    const ops = plainOps(this.maskHolder(uid)?.mask);
    const pick = this.masking === uid ? this.targets(uid) : ops.map((_, i) => i);
    this.maskClipboard = $state.snapshot(pick.map((i) => ops[i])) as MaskOp[];
  }

  /** Copy the selected components, then remove them: with paste, a move. */
  cutMaskOps(uid: string): void {
    const pick = this.targets(uid);
    if (!pick.length) return;
    this.copyMaskOps(uid);
    this.removeMaskOps(uid, pick);
  }

  /** Paste copied components into a step's mask and select them. */
  pasteMaskOps(uid: string): void {
    const s = this.maskHolder(uid);
    if (!s || !this.maskClipboard.length) return;
    if (this.holdsOwn(uid)) {
      const pasted = pasteOps([], $state.snapshot(this.maskClipboard) as MaskOp[]).ops;
      if (!s.mask?.op?.length) {
        const next = fromPlain(pasted);
        // A copy of a whole mask that is in the list: the step uses the same one.
        if (listedAs(next)) {
          s.mask = next;
          return this.changed();
        }
        this.makeMask(next.op ?? [], uid);
        if (next.invert) {
          this.recipe.masks![listed(this.masking) - 1].invert = true;
          this.changed();
        }
        return;
      }
      const number = this.listedFor(uid);
      if (number) {
        this.openListed(number, uid);
        return this.pasteMaskOps(listedId(number));
      }
    }
    s.mask ??= emptyMask();
    // A plain copy: structuredClone cannot copy the reactive proxies.
    const { ops, indices } = pasteOps(plainOps(s.mask), $state.snapshot(this.maskClipboard) as MaskOp[]);
    Object.assign(s.mask, fromPlain(ops));
    this.changed();
    this.startMasking(uid, indices[0]);
    this.selected = indices;
  }

  /**
   * Switch a step's whole mask on or off (D-73), or with `index`, one of
   * its components (D-75). Off is kept in the recipe; on is left out, so
   * recipes stay short and old builds can still open them.
   *
   * The two are linked (Phil, 2026-11-26): while the whole mask is off,
   * every component shows off, and the components keep their own
   * settings underneath, so switching the mask back on restores them.
   * Switching one component on while the mask is off overrides it: the
   * mask comes back on with only that component on, as the list showed.
   */
  toggleMaskOff(uid: string, index?: number): void {
    const m = this.maskHolder(uid)?.mask;
    if (!m) return;
    if (index !== undefined && m.off) {
      if (!m.op?.[index]) return;
      delete m.off;
      m.op.forEach((op, i) => {
        if (i === index) delete op.off;
        else op.off = true;
      });
      return this.changed();
    }
    const target = index === undefined ? m : m.op?.[index];
    if (!target) return;
    if (target.off) delete target.off;
    else target.off = true;
    this.changed();
  }

  /** Add a stroke to a brush component. */
  addStroke(uid: string, index: number, stroke: Stroke): void {
    const op = this.maskHolder(uid)?.mask?.op?.[index];
    if (op?.shape !== 'brush') return;
    op.stroke.push(stroke);
    this.changed();
  }

  /** Change one component's values (a radial's ends, a brightness range). */
  updateMaskOp(uid: string, index: number, patch: Partial<MaskOp>, commit = true): void {
    const ops = this.maskHolder(uid)?.mask?.op;
    if (!ops?.[index]) return;
    Object.assign(ops[index], patch);
    this.changed(commit);
  }

  /** Whether one component paints in, paints out or limits the others. */
  setMaskOpKind(uid: string, index: number, kind: MaskKind): void {
    const m = this.maskHolder(uid)?.mask;
    if (!m?.op?.[index]) return;
    const { order, ...next } = withKind(m, index, kind);
    Object.assign(m, next);
    if (this.masking === uid) {
      if (this.activeOp !== null) this.activeOp = order.indexOf(this.activeOp);
      this.selected = this.selected.map((i) => order.indexOf(i)).sort((a, b) => a - b);
    }
    this.changed();
  }

  /**
   * Remove components. Removing the last one removes the mask itself (an
   * empty mask would hide the step everywhere), which ends editing, or the
   * collage's piece it is the outline of.
   */
  removeMaskOps(uid: string, indices: number[]): void {
    const s = this.maskHolder(uid);
    const m = s?.mask;
    if (!s || !m?.op) return;
    // The next one in line may now say where the mask starts from.
    Object.assign(m, fromPlain(plainOps(m).filter((_, i) => !indices.includes(i)), m.invert));
    const of = outlined(uid);
    if (m.op.length === 0 && of) {
      // A piece's last part: the piece goes.
      const step = this.step(of.uid)!;
      this.dropPieces(step, (step.pieces ?? []).map((_, i) => i === of.i));
    } else if (m.op.length === 0 && listed(uid)) {
      // One of the list's: on this step alone, it goes, as the last part of a
      // step's mask always took it. While others use it, it stays, covering nothing.
      const from = this.maskFrom;
      if (from && usedOnce(listed(uid), this.maskUsers, this.maskLists)) return this.takeOffMask(from, true);
      delete m.invert;
      if (!this.maskUse(listed(uid)).any) return this.removeMask(listed(uid));
      this.activeOp = null;
      this.selected = [];
      this.resetPen();
    } else if (m.op.length === 0) {
      if (this.masking === uid) this.stopMasking();
      delete s.mask;
    } else if (this.masking === uid) {
      const before = this.activeOp;
      this.activeOp = afterRemoval(this.activeOp, indices);
      if (this.activeOp === null || before === null || indices.includes(before)) this.resetPen();
      this.selected = this.selected.flatMap((i) => {
        const j = afterRemoval(i, indices);
        return j === null ? [] : [j];
      });
    }
    this.changed();
  }

  /**
   * What holds the mask `uid` names: a jam, or one of the user's groups
   * (0.10.0), whose mask blends the group's result as a jam's does its own;
   * or a collage piece's outline, in the setlist's list.
   */
  maskHolder(uid: string | null): { mask?: Mask } | undefined {
    if (outlined(uid)) {
      const mask = this.outlineOf(uid);
      return mask && { mask };
    }
    if (listed(uid)) {
      const mask = this.recipe.masks?.[listed(uid) - 1];
      return mask && { mask };
    }
    return uid ? (this.step(uid) ?? this.jamGroup(uid)) : undefined;
  }

  /**
   * The mask being edited: its holder, a jam (with its number in the
   * stack, from 1) or a group, how the top bar names it, and its name alone.
   */
  get maskTarget(): {
    n: number;
    mask?: Mask;
    step?: StepState;
    group?: JamGroup;
    title: string;
    name: string;
    off: boolean;
    /** Its number in the setlist's list, if it is there; `listed` when it was
     *  opened from it, not as a Collage piece's. */
    number?: number;
    listed?: boolean;
    /** The steps and groups that show it, and the one whose card opened it. */
    on?: string[];
    from?: { id: string; name: string };
  } | null {
    const number = listed(this.masking);
    if (number) {
      const mask = this.recipe.masks?.[number - 1];
      if (!mask) return null;
      const from = this.maskFrom && listedAs(this.maskHolder(this.maskFrom)?.mask) === number ? { id: this.maskFrom, name: this.ownerName(this.maskFrom) } : undefined;
      return { n: 0, mask, title: `Mask: ${mask.name}`, name: mask.name, off: false, number, listed: true, on: this.maskOn(number), from };
    }
    const of = outlined(this.masking);
    const i = this.recipe.steps.findIndex((s) => s.uid === (of?.uid ?? this.masking));
    if (i >= 0) {
      const step = this.recipe.steps[i];
      const mask = of ? this.outlineOf(this.masking) : step.mask;
      if (of && !mask) return null;
      const number = of ? this.recipe.pieces?.[(step.pieces?.[of.i] ?? 0) - 1]?.mask : undefined;
      return { n: i + 1, number, mask, step, title: `Jam ${i + 1}: ${this.stepName(step)}`, name: this.stepName(step), off: !step.enabled };
    }
    const group = this.masking ? this.jamGroup(this.masking) : undefined;
    if (!group || !this.recipe.steps.some((s) => s.group === group.id)) return null;
    return { n: 0, mask: group.mask, group, title: `Group: ${group.name}`, name: group.name, off: !!group.off };
  }

  /**
   * Edit this step's mask on the preview, with component `index` active
   * (by default the last one, usually the newest).
   */
  startMasking(uid: string, index?: number): void {
    this.nameMask();
    if (!outlined(uid)) this.endCollage();
    // Open already (parts were pasted into it): still for the same jam.
    if (this.masking !== uid) {
      this.maskFrom = null;
      this.keepMask(uid);
    }
    const n = this.maskHolder(uid)?.mask?.op?.length ?? 0;
    this.pulling = null;
    this.masking = uid;
    this.activeOp = index ?? (n ? n - 1 : null);
    this.selected = this.activeOp === null ? [] : [this.activeOp];
    this.resetPen();
    this.refreshPictures();
    this.refreshEdges();
  }

  /** Done with a mask; with a Collage piece's, done cutting. */
  stopMasking(): void {
    if (outlined(this.masking)) return this.stopCollage();
    this.nameMask();
    const back = this.maskBack.at(-1);
    const rest = this.maskBack.slice(0, -1);
    this.endMasking();
    if (!back) return;
    const piece = outlined(back.id);
    if (piece) this.startCollage(piece.uid, 'cut');
    if (!this.maskHolder(back.id)?.mask) return;
    this.startMasking(back.id, back.index ?? undefined);
    this.maskFrom = back.from;
    this.maskWas = back.was;
    this.maskBack = rest;
  }

  private endMasking(): void {
    if (!this.masking) return;
    const number = listed(this.masking);
    const from = this.maskFrom;
    const made = this.maskNew === number;
    this.maskBack = [];
    this.masking = this.maskFrom = this.maskDraft = this.maskWas = null;
    this.maskNew = 0;
    this.activeOp = null;
    this.selected = [];
    this.penPlacing = false;
    this.penPoint = null;
    this.colorPin = null;
    this.dropPicture('step');
    this.maskEdges = new Map();
    this.edgeKeys.clear();
    if (!number || this.recipe.masks?.[number - 1]?.op?.some(drawn)) return;
    // Made just now and never drawn: the step it was for has none, as before.
    const holder = made && from ? this.maskHolder(from) : undefined;
    if (holder && listedAs(holder.mask) === number) delete holder.mask;
    this.removeMask(number);
  }

  setTool(patch: Partial<ToolState>): void {
    Object.assign(this.tool, patch);
    storageSet(TOOL_KEY, JSON.stringify($state.snapshot(this.tool)));
  }

  /**
   * How to ask the server about the mask being edited, with another mask in
   * its place: the setlist and where that goes, and a key of all it reads (the
   * photo, and the jams before it). Null while its jam does not run.
   */
  private maskProbe(): { key: string; ask: (mask: Mask) => Promise<Light> } | null {
    const doc = this.doc;
    const uid = this.masking;
    if (!doc || !uid) return null;
    const recipe = this.stageDto();
    // The jam's position among the jams sent (the ones that run), or a
    // group's number among the groups sent, which reads what its first
    // jam does.
    const running = this.recipe.steps.filter((s) => this.runs(s));
    // A piece's outline, and any mask that says so, reads the original photo: what
    // a first jam gets, with no smush that keeps its jams under it. One of the
    // list's with a part that reads the picture at the jam is asked about there,
    // in the jam's own place.
    const at = this.readsStep ? this.reader : null;
    const of = outlined(uid)?.uid ?? (at ? 0 : listed(uid));
    if (of) {
      const own = running.findIndex((s) => s.uid === of);
      if (own < 0 && !listed(uid)) return null;
      // One of the list's needs no jam of its own: any will carry it.
      const { group: _g, ...alone } = own < 0 ? { effect: 'hsl', seed: '0', params: {} } : recipe.steps[own];
      recipe.steps = [alone];
      delete recipe.groups;
      if (recipe.smush?.jams?.length) delete recipe.smush;
    }
    const holder = at ?? uid;
    const step = of ? 0 : running.findIndex((s) => s.uid === holder);
    const group = step < 0 ? this.wireGroupNumber(holder) : undefined;
    if (step < 0 && !group) return null;
    const first = group ? running.findIndex((s) => s.group === holder) : step;
    const { w, h } = this.target('fast');
    // Only what comes before counts, so painting asks for nothing. Nor do the
    // lists matter to an outline's: they hold what is being drawn.
    const lists = of || !usesLists(recipe, first) ? { masks: null, pieces: null } : {};
    const others = recipe.groups?.map((g, i) => (i === (group ?? 0) - 1 ? null : g));
    const key = JSON.stringify([doc.id, w, h, { ...recipe, ...lists, groups: others, steps: recipe.steps.slice(0, first) }]);
    const ask = async (mask: Mask) => {
      const asked = group
        ? { ...recipe, groups: recipe.groups?.map((g, i) => (i === group - 1 ? { ...g, mask } : g)) }
        : { ...recipe, steps: recipe.steps.map((s, i) => (i === step ? { ...s, mask } : s)) };
      return readAlpha(await api.maskView(doc.id, asked, Math.max(0, step), w, h, [255, 255, 255], group));
    };
    return { key, ask };
  }

  /**
   * The step or group whose picture the mask being edited gets, where a part
   * reads the picture at the step: for one of the list's, the one it was opened
   * from, or else the first that uses it. A piece is cut from the original.
   */
  private get reader(): string | null {
    const uid = this.masking;
    if (!uid || outlined(uid)) return null;
    const n = listed(uid);
    if (!n) return uid;
    const running = this.recipe.steps.filter((s) => this.runs(s));
    const runs = (id: string) => running.some((s) => s.uid === id || s.group === id);
    if (this.maskFrom && runs(this.maskFrom)) return this.maskFrom;
    const first = usersOf(n, this.maskUsers, this.maskLists).map((u) => ('effect' in u ? u.uid : u.id));
    return first.find(runs) ?? null;
  }

  /** A part of the mask being edited reads the picture at the step. */
  private get readsStep(): boolean {
    const ops = partsIn(this.maskTarget?.mask?.op ?? [], this.maskLists);
    return !outlined(this.masking) && ops.some((op) => (op.shape === 'brightness' || op.shape === 'color') && !op.original);
  }

  private dropPicture(which: 'original' | 'step'): void {
    this.pictureKeys[which] = '';
    if (this.maskPictures[which]) this.maskPictures = { ...this.maskPictures, [which]: null };
  }

  /** Where the pictures below lie on the photo: a crop made before the jams
   *  cuts them, one of the result does not. */
  get maskCanvas(): MaskBox {
    const p = this.photoSize;
    if (!p || !this.recipe.crop || this.cropsResult) return { x: 0, y: 0, w: 1, h: 1 };
    const c = cropRect(this.recipe.crop, p.w, p.h);
    return { x: c.x / p.w, y: c.y / p.h, w: c.w / p.w, h: c.h / p.h };
  }

  /**
   * The setlist and the jam in it, from 0, that a picture mask parts read
   * reaches: for the original, a first jam's, with no smush that keeps its
   * jams under it; or the jam or group `uid`'s.
   */
  private pictureAt(which: 'original' | 'step', uid: string | null): { recipe: RecipeDto; at: number } | null {
    const recipe = this.stageDto();
    if (which === 'original') {
      if (recipe.smush?.jams?.length) delete recipe.smush;
      delete recipe.groups;
      delete recipe.masks;
      delete recipe.pieces;
      return { recipe: { ...recipe, steps: [] }, at: 0 };
    }
    const running = this.recipe.steps.filter((s) => this.runs(s));
    const own = running.findIndex((s) => s.uid === uid);
    const at = own < 0 ? running.findIndex((s) => s.group === uid) : own;
    return at < 0 ? null : { recipe, at };
  }

  /**
   * Fetch the pictures that color and brightness parts read, each when a part
   * needs it and what makes it changed. The setlist's own masks need the
   * original too, for their thumbnails.
   */
  private refreshPictures(): void {
    const doc = this.doc;
    if (!doc) return;
    const uid = this.reader;
    const target = this.maskTarget;
    const lists = this.maskLists;
    if (!target && !lists.masks) return;
    const reading = partsIn(target?.mask?.op ?? [], lists).filter((op) => op.shape === 'brightness' || op.shape === 'color');
    const wants = {
      // On no jam yet, the original stands in for the jam's (rx-ui).
      original: !!lists.masks || reading.some((op) => op.original || !uid || !!outlined(this.masking)),
      step: !!uid && this.readsStep,
    };
    if (!wants.step) this.dropPicture('step');
    const { w, h } = this.target('fast');
    const asks = (['original', 'step'] as const).flatMap((which) => {
      const from = wants[which] ? this.pictureAt(which, uid) : null;
      if (!from) return [];
      // Only what comes before the jam counts, so painting asks for nothing;
      // its own group's mask is not blended yet.
      const { recipe, at } = from;
      const group = recipe.steps[at]?.group;
      const others = recipe.groups?.map((g, i) => (i + 1 === group ? null : g));
      const named = usesLists(recipe, at) ? {} : { masks: null, pieces: null };
      const key = JSON.stringify([doc.id, w, h, { ...recipe, ...named, groups: others, steps: recipe.steps.slice(0, at) }]);
      return key === this.pictureKeys[which] ? [] : [{ which, recipe, at, key }];
    });
    if (!asks.length) return;
    this.busy = true;
    this.pictureQueue.request(async () => {
      for (const { which, recipe, at, key } of asks) {
        if (this.doc?.id !== doc.id || this.pictureKeys[which] === key) continue;
        this.pictureKeys[which] = key;
        try {
          const read = await readPicture(await api.pictureBefore(doc.id, recipe, at, w, h));
          if (this.doc?.id === doc.id && this.pictureKeys[which] === key) this.maskPictures = { ...this.maskPictures, [which]: read };
        } catch (e) {
          if (this.pictureKeys[which] === key) this.pictureKeys[which] = '';
          // A picture too heavy to read live is not worth an error banner.
          if (!(e instanceof ApiError && e.status === 503)) this.fail(e);
        }
      }
    });
  }

  /**
   * Fetch the refined parts of the mask being edited, as the engine draws each
   * alone. Asked when a change is done, not at each move of a finger, and while
   * a slider of the edge moves: the picture settles onto the photo's edges.
   */
  private refreshEdges(): void {
    const lists = this.plainLists();
    const mine = $state.snapshot(this.maskTarget?.mask?.op ?? []) as MaskOp[];
    // Those inside the named masks it uses, too.
    const ops = partsIn(mine, lists).filter((op) => op.refine);
    const probe = ops.length ? this.maskProbe() : null;
    if (!probe) return;
    const uid = this.masking;
    const wanted = ops.map((op) => {
      const { opacity: _o, off: _off, ...part } = op;
      const one = { ...part, mode: 'add' } as MaskOp;
      return { shape: shapeKey(op), one, key: `${probe.key} ${JSON.stringify(one)}` };
    });
    if (wanted.every((w) => this.edgeKeys.get(w.shape) === w.key)) return;
    this.busy = true;
    this.edgeQueue.request(async () => {
      try {
        for (const w of wanted) {
          if (this.masking !== uid) return;
          if (this.edgeKeys.get(w.shape) === w.key) continue;
          const read = await probe.ask({ op: [w.one] });
          if (this.masking !== uid) return;
          // Those of shapes that are gone are let go.
          const keep = new Set(wanted.map((x) => x.shape));
          this.maskEdges = new Map([...this.maskEdges].filter(([k]) => keep.has(k))).set(w.shape, read);
          for (const k of this.edgeKeys.keys()) if (!keep.has(k)) this.edgeKeys.delete(k);
          this.edgeKeys.set(w.shape, w.key);
        }
      } catch (e) {
        if (!(e instanceof ApiError && e.status === 503)) this.fail(e);
      }
    });
  }

  // -------------------------------------------------------------------------
  // Pull (SPEC 8.2, D-64, D-68). Strokes and pins are drawn on the preview;
  // each one is a single history entry. While one is being drawn or moved
  // (or a slider dragged) it is already in the recipe, uncommitted, so the
  // preview follows the finger.

  /** The pull step being drawn and its number in the stack (from 1). */
  get pullTarget(): { n: number; step: StepState } | null {
    if (!this.pulling) return null;
    const i = this.recipe.steps.findIndex((s) => s.uid === this.pulling);
    return i < 0 ? null : { n: i + 1, step: this.recipe.steps[i] };
  }

  /** Something is being drawn or placed on the photo: one finger is its. */
  get drawing(): boolean {
    return !!this.maskTarget || !!this.pullTarget || this.placing;
  }

  startPulling(uid: string): void {
    if (!this.step(uid)) return;
    this.endCollage();
    this.endMasking();
    this.fullView = false;
    if (this.pulling !== uid) this.pullSel = null;
    this.pulling = uid;
  }

  stopPulling(): void {
    this.pulling = null;
    this.pullSel = null;
  }

  /**
   * What the pull card's sliders change (D-68): the selected brush or pin,
   * or with none the next stroke or pin. Touching a marker or a pin selects
   * it, and so does drawing or placing one; New, a tool change and undo
   * select none.
   */
  pullSel = $state<PullSel | null>(null);

  /** The pull step's strokes and pins, as they stand. */
  get pullMarks(): PullMark[] {
    return this.pullTarget?.step.pull ?? [];
  }

  /** The selected brush (in Draw): its key, its strokes' places, and the first of them, whose settings it shows. */
  get selectedBrush(): { key: number; strokes: number[]; first: PullStroke } | null {
    const sel = this.pullSel;
    if (!sel || !('brush' in sel) || this.pullTool.mode !== 'draw') return null;
    const marks = this.pullMarks;
    const strokes = brushStrokes(marks, sel.brush);
    return strokes.length ? { key: sel.brush, strokes, first: marks[strokes[0]] as PullStroke } : null;
  }

  /** The selected pin (in Pins), with its place in the list. */
  get selectedPin(): { i: number; pin: PullPin } | null {
    const sel = this.pullSel;
    if (!sel || !('pin' in sel) || this.pullTool.mode !== 'pins') return null;
    const m = this.pullMarks[sel.pin];
    return m && isPin(m) ? { i: sel.pin, pin: m } : null;
  }

  /**
   * The size of a new brush or pin on the photo: the tool's, which is set
   * against the screen, so zoomed in it pulls a smaller part of the photo.
   */
  get newPullSize(): number {
    return roundSize(this.pullTool.size / this.view.z);
  }

  /** What the next stroke is drawn with: the selected brush's settings, else the tool's. */
  strokeSettings(): { size: number; strength: number } {
    const b = this.selectedBrush?.first;
    return b ? { size: b.size, strength: b.strength } : { size: this.newPullSize, strength: this.pullTool.strength };
  }

  /** Select the brush of the stroke at place `i`, or the pin there. */
  selectMark(i: number): void {
    const key = brushKey(this.pullMarks, i);
    this.pullSel = key !== null ? { brush: key } : this.pullMarks[i] ? { pin: i } : null;
  }

  /** New (the + button): select nothing, so the sliders set the next stroke or pin. */
  newMark(uid: string): void {
    this.startPulling(uid);
    this.pullSel = null;
  }

  /**
   * Change the selected brush (every stroke of it) or pin: live while a
   * slider moves, kept as one undo step when `commit`. With nothing
   * selected the tool changes, for the next stroke or pin.
   */
  adjustPull(patch: { size?: number; strength?: number }, commit: boolean): void {
    const brush = this.selectedBrush;
    const pin = this.selectedPin;
    if (!brush && !pin) {
      this.setPullTool(patch);
      return;
    }
    const size = patch.size === undefined ? undefined : roundSize(patch.size);
    const marks = $state.snapshot(this.pullMarks) as PullMark[];
    if (brush) {
      for (const i of brush.strokes) {
        const s = marks[i] as PullStroke;
        marks[i] = { ...s, ...(size === undefined ? {} : { size }), ...(patch.strength === undefined ? {} : { strength: patch.strength }) };
      }
    } else if (pin && size !== undefined) {
      marks[pin.i] = { ...pin.pin, size };
    }
    this.liveMarks(marks);
    if (commit) this.endMarks(marks);
  }

  /** Remove the selected brush (all its strokes) or pin. Undoable. */
  deleteSelected(): void {
    const s = this.pullTarget?.step;
    const gone = new Set(this.selectedBrush?.strokes ?? (this.selectedPin ? [this.selectedPin.i] : []));
    if (!s?.pull || !gone.size) return;
    const next = ($state.snapshot(s.pull) as PullMark[]).filter((_, i) => !gone.has(i));
    if (next.length) s.pull = next;
    else delete s.pull;
    this.pullSel = null;
    this.changed();
  }

  // -------------------------------------------------------------------------
  // Edit mode for the step stack (SPEC 9.5): one line per step, to select
  // several, re-roll, duplicate, remove and drag into order.

  editingSteps = $state(false);
  /**
   * The steps selected in Edit mode, by uid. Kept here so the pane's
   * header can count them (0.10.0); see StepEditList for the rest.
   */
  picked = $state<string[]>([]);

  startEditingSteps(): void {
    if (!this.recipe.steps.length) return;
    this.endWork();
    this.picked = [];
    this.editingSteps = true;
  }

  stopEditingSteps(): void {
    this.editingSteps = false;
    this.picked = [];
  }

  /** The selected steps that still exist (undo may have taken some). */
  get pickedLive(): string[] {
    return this.picked.filter((u) => this.recipe.steps.some((s) => s.uid === u));
  }

  /** The marks as they were before the change under way, kept aside meanwhile. */
  private marksBefore: PullMark[] | null = null;

  /** The marks before the change under way (or as they are, if none is), as a fresh list. */
  pullBase(): PullMark[] {
    return [...(this.marksBefore ?? ($state.snapshot(this.pullMarks) as PullMark[]))];
  }

  /** Show the pull step with these marks, without a history entry. */
  liveMarks(marks: PullMark[]): void {
    const s = this.pullTarget?.step;
    if (!s) return;
    this.marksBefore ??= $state.snapshot(s.pull ?? []) as PullMark[];
    s.pull = marks;
    this.changed(false);
  }

  /**
   * The change is done: keep these marks (one undo step), or with null
   * put the step back as it was (a cancelled drag, or nothing changed).
   */
  endMarks(marks: PullMark[] | null): void {
    const s = this.pullTarget?.step;
    const before = this.pullBase();
    const live = this.marksBefore !== null;
    this.marksBefore = null;
    if (!s) return;
    const keep = marks !== null && JSON.stringify(marks) !== JSON.stringify(before);
    if (!keep && !live) return; // nothing was shown, nothing to undo
    const next = keep ? marks : before;
    if (next.length) s.pull = next;
    else delete s.pull;
    this.changed(keep);
  }

  /** The stroke being drawn changed: show it on top, without a history entry. */
  livePull(stroke: PullStroke): void {
    if (!moves(stroke)) return;
    this.liveMarks([...this.pullBase(), stroke]);
  }

  /**
   * The stroke is finished: keep it on top (one undo step), in the
   * selected brush, else in a new one, which is then selected so the next
   * strokes join it. A stroke that moved nothing is dropped.
   */
  endPull(stroke: PullStroke | null): void {
    if (!stroke || !moves(stroke)) {
      this.endMarks(null);
      return;
    }
    const marks = this.pullBase();
    const key = this.selectedBrush?.key;
    let brush = key ?? 0;
    if (brush <= 0) {
      brush = nextBrush(marks);
      // A stroke from before brushes gets a real one when another joins it.
      if (key !== undefined) for (const i of brushStrokes(marks, key)) marks[i] = { ...(marks[i] as PullStroke), brush };
    }
    marks.push({ ...stroke, brush });
    this.endMarks(marks);
    this.pullSel = { brush };
  }

  setPullTool(patch: Partial<PullTool>): void {
    this.pullTool = cleanPullTool({ ...$state.snapshot(this.pullTool), ...patch });
    storageSet(PULL_TOOL_KEY, JSON.stringify(this.pullTool));
  }

  /** Draw a region band on the preview while it is being dragged. */
  showRegion(s: number, e: number): void {
    clearTimeout(this.regionTimer);
    this.regionHint = { s, e };
  }

  /** Fade the band out a moment after the drag ends. */
  hideRegion(): void {
    clearTimeout(this.regionTimer);
    this.regionTimer = setTimeout(() => (this.regionHint = null), REGION_LINGER_MS);
  }

  /**
   * Replace the recipe with one loaded from a file, or with a preset
   * (`preset` names it; its steps then form a group). `mine`: it was made on
   * the open photo, so it brings a raw's look back with it.
   */
  loadRecipe(dto: RecipeDto, preset?: string, mine = false): void {
    this.endWork(); // every step is replaced
    const group = preset ? this.newGroup(preset, dto) : undefined;
    // The setlist's own groups (0.10.0), unless it comes in as a preset:
    // then its jams are the preset's group, one level only.
    const own: JamGroup[] = group ? [] : (dto.groups ?? []).map((g, i) => jamGroupFrom(g, i));
    const toState = ({ group: n, ...s }: WireStep): StepState => {
      const g = group?.id ?? (n ? own[n - 1]?.id : undefined);
      return { ...s, params: { ...s.params }, uid: newUid(), enabled: true, ...(g ? { group: g } : {}) };
    };
    this.recipe = normalize(
      {
        encoding: dto.encoding,
        channels: dto.channels,
        layout: dto.layout,
        work_size: dto.work_size,
        scale_back: dto.scale_back,
        crop: dto.crop,
        crop_result: dto.crop_result,
        frame: dto.frame,
        paper: dto.paper,
        develop: loadedDevelop(dto.develop, mine, this.doc?.developing),
        pictures: dto.pictures,
        sounds: dto.sounds,
        ...listsOf(dto),
        lists_version: LISTS, // the server has seen to an older setlist's
        steps: dto.steps.map(toState),
        groups: group ? [group] : own,
        // A project's smush (a setlist file has none; a preset never).
        ...(dto.smush && !group
          ? { smush: { picture: dto.smush.picture, count: dto.smush.count, jams: (dto.smush.jams ?? []).map(toState) } }
          : {}),
      },
      (e) => this.effect(e), // the server already checked and upgraded them
    );
    this.changed();
    void this.checkPictures();
    void this.checkSounds();
  }

  /** Add a recipe's steps after the current ones; from a preset, as a group. */
  appendRecipe(dto: RecipeDto, preset?: string): void {
    // The added steps keep the sample format they were saved with, even if
    // this recipe's differs. (Pixel effects have none to keep.)
    const group = preset ? this.newGroup(preset, dto) : undefined;
    // Its named masks and pieces come along, numbered after ours.
    const { lists, moved } = joinLists($state.snapshot(this.recipe) as RecipeState, dto);
    Object.assign(this.recipe, lists);
    for (const { group: _own, ...s } of dto.steps) {
      this.recipe.steps.push({
        ...groups.stackForm(moved(s), dto, this.recipe, this.samples),
        uid: newUid(),
        enabled: true,
        ...(group ? { group: group.id } : {}),
      });
    }
    if (group) this.recipe.groups = [...(this.recipe.groups ?? []), group];
    // Its pictures join the card (the same picture is one entry).
    const brought = cleanPictures(dto.pictures);
    if (brought) this.recipe.pictures = { ...brought, ...(this.recipe.pictures ?? {}) };
    const sounds = cleanPictures(dto.sounds);
    if (sounds) this.recipe.sounds = { ...sounds, ...(this.recipe.sounds ?? {}) };
    if (this.maskNew && this.recipe.masks?.[this.maskNew - 1]?.op?.some(drawn)) this.maskNew = 0;
    this.changed();
    void this.checkPictures();
    void this.checkSounds();
  }

  // -------------------------------------------------------------------------
  // Preset groups (SPEC 4e): see groups.ts.

  /** Whether an effect reads samples (and so can have its encoding pinned). */
  private samples = (effect: string) => usesSamples(this.effect(effect));

  /** A group for a preset's steps; its base is the preset as saved. */
  private newGroup(preset: string, dto: RecipeDto): PresetGroup {
    const { lists, steps } = onlyUsed(dto, dto.steps.map((s) => groups.presetForm(s, dto, dto, this.samples)));
    return {
      id: newUid(),
      preset,
      encoding: dto.encoding,
      channels: dto.channels,
      ...(dto.layout && dto.layout !== 'normal' ? { layout: dto.layout } : {}),
      base: steps,
      ...(lists.masks || lists.pieces ? { lists } : {}),
    };
  }

  /** Drop group marks that no longer hold (a step removed, the stack cleared). */
  private tidyGroups(): void {
    // A smush's kept jams keep their groups (see normalize).
    const kept = this.recipe.smush?.jams ?? [];
    const t = groups.tidy([...kept, ...this.recipe.steps], this.recipe.groups);
    const live = t.steps.slice(kept.length);
    if (live.some((s, i) => s !== this.recipe.steps[i])) this.recipe.steps = live;
    if (this.recipe.smush && t.steps.slice(0, kept.length).some((s, i) => s !== kept[i]))
      this.recipe.smush.jams = t.steps.slice(0, kept.length);
    if (t.groups.length !== (this.recipe.groups?.length ?? 0)) this.recipe.groups = t.groups;
  }

  groupOf(id: string): PresetGroup | undefined {
    const g = this.recipe.groups?.find((g) => g.id === id);
    return g && groups.isPreset(g) ? g : undefined;
  }

  /** The group's steps differ from the preset's settings. */
  groupModified(id: string): boolean {
    const g = this.groupOf(id);
    return !!g && groups.isModified(g, this.recipe.steps, this.recipe, this.samples, this.recipe);
  }

  moveGroup(id: string, by: -1 | 1, commit = true): boolean {
    const moved = groups.moveGroup(this.recipe.steps, id, by);
    if (!moved) return false;
    this.recipe.steps = moved;
    this.changed(commit);
    return true;
  }

  canMoveGroup(id: string, by: -1 | 1): boolean {
    return groups.moveGroup(this.recipe.steps, id, by) !== null;
  }

  /** Put the preset's steps back as they were added, in place. Undoable. */
  revertGroup(id: string): void {
    const g = this.groupOf(id);
    const steps = this.recipe.steps;
    const i = steps.findIndex((s) => s.group === id);
    if (!g || i < 0) return;
    const [a, b] = groups.blockAt(steps, i);
    if (steps.slice(a, b).some((s) => this.worksOn(s.uid))) this.endWork();
    // Its named masks and pieces come back as they were too.
    const { lists, moved } = joinLists(this.plainLists(), $state.snapshot(g.lists ?? {}) as Lists);
    this.setLists(lists);
    const fresh = g.base.map((s) => ({
      ...groups.stackForm(moved($state.snapshot(s) as StepDto), g, this.recipe, this.samples),
      uid: newUid(),
      enabled: true,
      group: id,
    }));
    this.recipe.steps = [...steps.slice(0, a), ...fresh, ...steps.slice(b)];
    this.changed();
  }

  /** Keep the steps but drop the label (either kind of group). Undoable. */
  /**
   * The jams in this order, with `was` for the groups (those of the drag's
   * start: one emptied on the way comes back with its mask when the drag does).
   * Without `commit` it is only shown, and no undo step.
   */
  arrange(steps: StepState[], was: AnyGroup[], commit: boolean): void {
    this.recipe.steps = steps;
    this.recipe.groups = [...was];
    this.changed(commit);
  }

  ungroup(id: string): void {
    // The group's mask goes with it.
    if (this.masking === id) this.endMasking();
    this.recipe.groups = (this.recipe.groups ?? []).filter((g) => g.id !== id);
    this.changed();
  }

  // -------------------------------------------------------------------------
  // Groups of the user's own (0.10.0): see JamGroup and groups.ts.

  jamGroup(id: string): JamGroup | undefined {
    const g = this.recipe.groups?.find((g) => g.id === id);
    return g && !groups.isPreset(g) ? g : undefined;
  }

  /** Whether `uids` can become a group: two or more, none grouped already. */
  canGroup(uids: string[]): boolean {
    return groups.gather(this.recipe.steps, uids, '') !== null;
  }

  /**
   * Group the steps `uids`, gathered where the first of them is. Returns
   * the new group's id, or null if they cannot be grouped.
   */
  groupSteps(uids: string[]): string | null {
    const id = newUid();
    const steps = groups.gather(this.recipe.steps, uids, id);
    if (!steps) return null;
    const moved = steps.some((s, i) => s.uid !== this.recipe.steps[i].uid);
    const name = groups.groupName(this.recipe.groups);
    this.recipe.groups = [...(this.recipe.groups ?? []), { id, name }];
    this.recipe.steps = steps;
    this.changed();
    if (moved) this.flash(`${name}: its jams moved together`);
    return id;
  }

  /** The group whose steps are exactly `uids`, if they are one of the user's. */
  groupOfAll(uids: string[]): JamGroup | undefined {
    const first = this.recipe.steps.find((s) => s.uid === uids[0]);
    const g = first?.group ? this.jamGroup(first.group) : undefined;
    if (!g) return undefined;
    const mine = this.recipe.steps.filter((s) => s.group === g.id).map((s) => s.uid);
    return mine.length === uids.length && mine.every((u) => uids.includes(u)) ? g : undefined;
  }

  /** Name a group; blank keeps the one it has. */
  renameGroup(id: string, name: string): void {
    const g = this.jamGroup(id);
    const n = name.trim().slice(0, MAX_JAM_NAME);
    if (!g || !n || n === g.name) return;
    g.name = n;
    this.changed();
  }

  /** Switch a group off (its jams leave the render) or back on. */
  toggleGroupOff(id: string): void {
    const g = this.jamGroup(id);
    if (!g) return;
    if (g.off) delete g.off;
    else g.off = true;
    this.changed();
  }

  /** A group's opacity, 0..1 (1 unless set). */
  groupOpacity(g: JamGroup): number {
    const v = g.opacity;
    return typeof v === 'number' && v >= 0 && v <= 1 ? v : 1;
  }

  /** Set a group's opacity; 1 removes it. */
  setGroupOpacity(id: string, value: number, commit = true): void {
    const g = this.jamGroup(id);
    if (!g) return;
    const v = Math.round(Math.min(1, Math.max(0, value)) * 100) / 100;
    if (v >= 1) delete g.opacity;
    else g.opacity = v;
    this.changed(commit);
  }

  // -------------------------------------------------------------------------
  // Smushing (0.10.0, SPEC 8.6): the jams at the top pressed into one
  // picture on the server, so only the jams below re-render. Always
  // "through here": a jam's picture holds every jam above it.

  /** The server is rendering a smush. */
  smushing = $state(false);
  private rebuilding = false;

  /**
   * A group's number as sent (from 1), as wireGroups numbers them: in
   * order of their first jam that runs, kept smushed jams first. None for
   * a group that does not run.
   */
  private wireGroupNumber(id: string): number | undefined {
    const seen: string[] = [];
    for (const s of [...(this.recipe.smush?.jams ?? []), ...this.recipe.steps]) {
      if (!s.group || !this.runs(s) || !this.jamGroup(s.group) || seen.includes(s.group)) continue;
      seen.push(s.group);
    }
    const i = seen.indexOf(id);
    return i < 0 ? undefined : i + 1;
  }

  /** The jams a render now would run, as the opened bottom bar names them:
   *  the same ones, in the same order, as `dto()` sends. */
  private jamsSent(): JamName[] {
    return this.recipe.steps.flatMap((s, i) => (this.runs(s) ? [{ n: i + 1, name: this.stepName(s), effect: s.effect }] : []));
  }

  /** A jam that runs: on, and not in a group switched off. */
  private runs(s: StepState): boolean {
    return s.enabled && !(s.group && this.jamGroup(s.group)?.off);
  }

  /**
   * How many jams a smush through these takes: every one down to the
   * lowest of them, and the rest of its group (a group is never cut).
   */
  smushThrough(uids: string[]): number {
    const steps = this.recipe.steps;
    let end = 0;
    steps.forEach((s, i) => {
      if (uids.includes(s.uid)) end = i + 1;
    });
    const g = end ? steps[end - 1].group : undefined;
    while (g && end < steps.length && steps[end].group === g) end++;
    return end;
  }

  /**
   * A smush can keep its jams unless it sits on a one-way one (a project
   * saved without them): the jams before it are gone.
   */
  get smushCanKeep(): boolean {
    return !this.recipe.smush || this.recipe.smush.jams.length > 0;
  }

  /** The pictures and sounds a jam names. */
  private assetIds(s: StepDto): string[] {
    return (this.effect(s.effect)?.params ?? [])
      .filter((p) => (p.kind === 'picture' || p.kind === 'sound') && s.params[p.name])
      .map((p) => s.params[p.name]);
  }

  /**
   * The pictures and sounds only the smushed jams use (no jam below
   * them does): what a project saved without them leaves out. Their ids,
   * names and size in bytes.
   */
  keptAssets(): { ids: string[]; names: string[]; bytes: number } {
    const ids = onlyKept(this.recipe.smush?.jams ?? [], this.recipe.steps, (s) => this.assetIds(s));
    const names: string[] = [];
    let bytes = 0;
    for (const id of ids) {
      const name = this.recipe.pictures?.[id] ?? this.recipe.sounds?.[id];
      if (!name) continue;
      names.push(name);
      bytes += this.pictureInfo[id]?.size ?? this.soundInfo[id]?.size ?? 0;
    }
    return { ids, names, bytes };
  }

  /**
   * Smush the first `through` jams, at once (no sheet; undo takes it
   * back): the server renders them at full size and holds the picture,
   * and they leave the list. They are always kept while the page is open,
   * so Unsmush always works; the smush's `keep` says only whether a
   * saved project carries them (see saved()).
   */
  async smush(through: number): Promise<void> {
    if (!this.doc || this.smushing || through < 1) return;
    const steps = this.recipe.steps;
    const top = steps.slice(0, through);
    const running = top.filter((s) => this.runs(s)).length;
    if (!running) return;
    this.smushing = true;
    try {
      const made = await api.smush(this.doc.id, this.dto(), running);
      const old = this.recipe.smush;
      if (top.some((s) => this.worksOn(s.uid) || (!!s.group && this.worksOn(s.group)))) this.endWork();
      this.recipe.steps = steps.slice(through);
      this.recipe.smush = {
        picture: made.picture,
        count: (old?.count ?? 0) + running,
        bytes: made.bytes,
        jams: this.smushCanKeep ? [...(old?.jams ?? []), ...($state.snapshot(top) as StepState[])] : [],
        ...(old?.keep === false ? { keep: false } : {}),
      };
      this.picked = [];
      this.changed();
      this.flash(`Smushed ${this.recipe.smush.count} ${this.recipe.smush.count === 1 ? 'jam' : 'jams'} into one picture`);
    } catch (e) {
      this.fail(e);
    } finally {
      this.smushing = false;
    }
  }

  /** Whether a saved project carries the smushed jams (on unless set off). Undoable. */
  setSmushKeep(on: boolean): void {
    const s = this.recipe.smush;
    if (!s || (s.keep !== false) === on) return;
    if (on) delete s.keep;
    else s.keep = false;
    this.changed();
  }

  /** Bring a smush's kept jams back on top. Undoable. */
  unsmush(): void {
    const s = this.recipe.smush;
    if (!s?.jams.length) return;
    // Back folded, as only one card is open at a time; as they went in (their
    // uids keep it) when every card in the list is open.
    if (!this.recipe.steps.every((j) => this.opened[j.uid])) for (const j of s.jams) delete this.opened[j.uid];
    this.recipe.steps = [...s.jams, ...this.recipe.steps];
    delete this.recipe.smush;
    this.changed();
    this.flash(`Unsmushed: ${s.jams.length === 1 ? 'the jam is' : `${s.jams.length} jams are`} back`);
  }

  /**
   * A new photo keeps the jams but not a smush, which is a picture of the
   * last one: kept jams come back, a one-way smush is let go.
   */
  private dropSmush(): void {
    const s = this.recipe.smush;
    if (!s) return;
    if (s.jams.length) this.recipe.steps = [...s.jams, ...this.recipe.steps];
    delete this.recipe.smush;
    this.changed();
  }

  /**
   * Make the smushed picture again from its kept jams, when the server no
   * longer holds it (restarted since, or a reload). Rendering is
   * deterministic, so it is the same picture, under the same fingerprint.
   */
  private async rebuildSmush(): Promise<void> {
    const s = this.recipe.smush;
    if (!s?.jams.length || !this.doc || this.rebuilding) return;
    this.rebuilding = true;
    try {
      const r = $state.snapshot(this.recipe) as RecipeState;
      const whole: RecipeState = { ...r, steps: [...(r.smush?.jams ?? []), ...r.steps], smush: undefined };
      const made = await api.smush(this.doc.id, this.dto(false, whole), s.jams.filter((j) => this.runs(j)).length);
      if (this.recipe.smush) {
        this.recipe.smush.picture = made.picture;
        this.recipe.smush.bytes = made.bytes;
      }
      this.error = null;
      this.changed(false);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.rebuilding = false;
    }
  }

  /**
   * Write the group's steps (the ones switched on) to its preset, after
   * the user confirms, and make them the group's new base.
   */
  async updatePreset(id: string): Promise<void> {
    const g = this.groupOf(id);
    if (!g) return;
    const now = groups.currentForm(g, $state.snapshot(this.recipe.steps) as StepState[], this.recipe, this.samples);
    const { lists, steps } = onlyUsed(this.plainLists(), now);
    if (!steps.length) {
      this.flash('Turn a jam on first: a setlist needs at least one');
      return;
    }
    const n = steps.length === 1 ? '1 jam' : `${steps.length} jams`;
    if (!confirm(`Replace the setlist "${g.preset}" with these ${n}?`)) return;
    try {
      const recipe: RecipeDto = {
        encoding: g.encoding,
        channels: g.channels,
        ...(g.layout ? { layout: g.layout } : {}),
        ...lists,
        steps,
      };
      await api.savePreset(g.preset, recipe, true);
      g.base = recipe.steps;
      if (lists.masks || lists.pieces) g.lists = lists;
      else delete g.lists;
      this.changed();
      this.flash(`Updated setlist ${g.preset}`);
      await this.loadPresets();
    } catch (e) {
      this.fail(e);
    }
  }

  // -------------------------------------------------------------------------
  // Presets: recipes saved on the server, shared by every device using it.

  async loadPresets(): Promise<void> {
    if (!this.config?.presets) return;
    try {
      this.presets = await api.listPresets();
    } catch (e) {
      this.fail(e);
    }
  }

  /** Use a preset: replace the recipe, or add its steps (`append`). Undoable. */
  async applyPreset(name: string, append = false): Promise<void> {
    try {
      const dto = await api.getPreset(name);
      if (append) this.appendRecipe(dto, name);
      else {
        this.loadRecipe(dto, name);
        this.markSaved(this.snapshot()); // it is a setlist already
      }
      this.flash(`${append ? 'Added' : 'Loaded'} ${name}`);
    } catch (e) {
      this.fail(e);
    }
  }

  /**
   * Save the recipe as a preset. A taken name is replaced only after the
   * user confirms. Returns true once saved.
   */
  async savePreset(name: string): Promise<boolean> {
    const recipe = this.dto(true);
    const snap = this.snapshot();
    try {
      let saved: string;
      try {
        saved = await api.savePreset(name, recipe, false);
      } catch (e) {
        if (!(e instanceof ApiError && e.status === 409)) throw e;
        if (!confirm(`Replace the setlist "${name.trim()}"?`)) return false;
        saved = await api.savePreset(name, recipe, true);
      }
      this.flash(`Saved setlist ${saved}`);
      // A setlist belongs to no photo: a crop or a smush is not in it.
      const r = this.recipe;
      if (!r.crop && !r.frame && !r.paper && isAsShot(r.develop) && !r.smush) this.markSaved(snap);
      await this.loadPresets();
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  async deletePreset(name: string): Promise<void> {
    try {
      await api.deletePreset(name);
      await this.loadPresets();
    } catch (e) {
      this.fail(e);
    }
  }

  // -------------------------------------------------------------------------
  // Preview

  /** The preview area's size in CSS pixels, and the device pixel ratio. */
  setViewport(w: number, h: number, dpr: number): void {
    this.box = { w, h, dpr };
    if (this.zoomed) this.setView(this.view); // keep it valid; a new patch follows
    // The panel animates (or follows a finger), so the stage resizes every
    // frame: the photo scales with it, and a sharper render waits until it
    // holds still, if it grew enough to need one.
    clearTimeout(this.resizeTimer);
    this.resizeTimer = setTimeout(() => {
      const old = this.renderedBox;
      const grew = w * dpr > old.w * old.dpr * 1.1 || h * dpr > old.h * old.dpr * 1.1;
      if (!this.zoomed && this.doc && grew) this.render('full');
    }, 150);
  }

  // -------------------------------------------------------------------------
  // Zoom (SPEC 9.6)

  /** The stage and photo sizes the zoom works with, once both are known. */
  get geometry(): Geometry | null {
    return this.geometryOf(this.stageSize);
  }

  /** The same for a picture of another canvas. */
  geometryOf(c: Size | null): Geometry | null {
    if (!c || this.box.w <= 0 || this.box.h <= 0) return null;
    const paper = this.stagePaper;
    return geometry(this.box, c, this.box.dpr, paper && paperShares(paper.border, c));
  }

  // -------------------------------------------------------------------------
  // Work size (SPEC 5b): the canvas the steps run on.

  /**
   * What the steps start from: the crop of the photo (the whole photo
   * without one, or when the crop frames the result, D-69).
   */
  /** The photo's quarter turns (0 to 3). */
  get turns(): number {
    return this.recipe.frame?.turns ?? 0;
  }

  /**
   * The photo's size the right way up: as opened (EXIF orientation
   * applied), then turned by the setlist's quarter turns. The crop, masks
   * and pulls are shares of this.
   */
  get photoSize(): Size | null {
    const d = this.doc;
    return d ? turnedSize(d.width, d.height, this.turns) : null;
  }

  get croppedSize(): Size | null {
    const p = this.photoSize;
    if (!p) return null;
    const c = cropRect(this.recipe.crop_result ? undefined : this.recipe.crop, p.w, p.h);
    return { w: c.w, h: c.h };
  }

  /** The crop frames the finished picture rather than the photo. */
  get cropsResult(): boolean {
    return !!this.recipe.crop && !!this.recipe.crop_result;
  }

  /** A size, cut to the crop of the result if there is one. */
  private framed(s: Size): Size {
    if (!this.cropsResult) return s;
    const c = cropRect(this.recipe.crop, s.w, s.h);
    return { w: c.w, h: c.h };
  }

  /** How masks (shares of the whole photo) sit on the cropped canvas; null without a crop. */
  get maskFrame(): PhotoFrame | null {
    // Measured on the photo the right way up, as the masks are.
    const d = this.photoSize;
    const { crop } = this.stagePlace;
    if (!d || !crop) return null;
    return photoFrame(cropRect(crop, d.w, d.h), d.w, d.h);
  }

  /**
   * The picture shown, at full resolution: the size the jams run on (the
   * crop, shrunk to the work size), or with a crop of the result, the
   * frame cut from that. 100% zoom is this, and zoomed patches are
   * measured in it, as the server measures them.
   */
  get canvasSize(): Size | null {
    return this.canvasOf(this.recipe);
  }

  /** The same of what the stage shows, which may leave a tilt off. */
  get stageSize(): Size | null {
    return this.canvasOf(this.stagePlace);
  }

  /** The canvas a render of `recipe` fills. */
  private canvasOf(recipe: Pick<RecipeDto, 'crop' | 'crop_result' | 'work_size' | 'frame'>): Size | null {
    return this.doc ? canvasOf(recipe, { w: this.doc.width, h: this.doc.height }) : null;
  }

  /**
   * The canvas of the picture on screen now, which a new render may be about
   * to replace; `canvasSize` is the recipe's.
   */
  get shownCanvas(): Size | null {
    if (this.comparing && this.originalUrl) return this.originalCanvas;
    return this.justCropped?.canvas ?? this.imageCanvas;
  }

  /** The size `scale_back` gives: the crop's (or the frame of the whole photo). */
  get scaledBackSize(): Size | null {
    const c = this.croppedSize;
    return c && this.framed(c);
  }

  /** The finished picture's size: what the jams run on, or scaled back to the
   *  crop's. */
  get pictureSize(): Size | null {
    return this.recipe.scale_back ? this.scaledBackSize : this.canvasSize;
  }

  /** The exported file's size: the picture on its canvas, if it has one. */
  get outputSize(): Size | null {
    const s = this.pictureSize;
    return s && fileSize(this.recipe.paper, s);
  }

  // -------------------------------------------------------------------------
  // Crop (SPEC 5d): a frame over the whole, unbent photo; Done applies it.

  /**
   * The crop being edited, as shares of the photo; whether it frames the
   * result (D-69); and the pictures to frame: the photo unbent, or the
   * whole result. Each is fetched when first shown.
   */
  cropping = $state<{
    rect: Crop;
    result: boolean;
    /** Straighten and perspective, as the sliders have them. */
    tilt: Tilt;
    paper: Paper;
    /** What it was opened for: something on the canvas (`pickThing`). */
    open?: string;
    photo: string | null;
    bent: string | null;
    /** The rect, result and tilt it opened with (`cropChoice`): with them
     *  unchanged, Crop leaves the setlist as it is. */
    before: string;
    /** The jams, once a shape or a text among them changed on the Canvas tab. */
    steps: StepState[] | null;
    /** The finished picture with those, and how it lies (`cropPlace`). */
    made: { url: string; place: string } | null;
  } | null>(null);

  readonly noun = JAM;

  // The crop screen is rx-ui's (CropScreen.svelte); this is what it asks of
  // its host (crophost.ts).

  /** The picture under the crop frame, not tilted: the page does that. Turned
   *  since it was made, it comes with the turns it is behind by. */
  get cropPicture(): { url: string; spin: number } | null {
    const url = this.cropUrl;
    if (url) return { url, spin: 0 };
    const s = this.cropSpin;
    return s && { url: s.url, spin: (((s.deg / 90) % 4) + 4) % 4 };
  }

  get cropSize(): Size | null {
    return this.photoSize;
  }

  get cropResult(): boolean {
    return !!this.cropping?.result;
  }

  get cropTilt(): Tilt {
    return this.cropping?.tilt ?? LEVEL;
  }

  setCropPaper(p: Paper): void {
    if (this.cropping) this.cropping.paper = p;
  }

  /** The picture the crop screen would leave: the one made there, or the stage's
   *  until something in it changed. One a moment behind a finger will do. */
  get paperPicture(): { url: string } | null {
    const c = this.cropping;
    if (c?.made) return c.made.place === this.cropPlace(c) ? c.made : null;
    if (!c || !this.imageUrl || this.imageRevision !== this.revision || this.cropChoice(c) !== c.before) return null;
    return { url: this.imageUrl };
  }

  /** The shapes and texts in the photo, on the Canvas tab, among the other jams.
   *  They count from Crop on, as all there. */
  get cropSteps(): Inside[] {
    const steps = this.cropping?.steps ?? this.recipe.steps;
    return insideOf(steps, (s) => this.runs(s), (s) => stepName(s, steps));
  }

  /** From where they lie to the photo as it is tilted now: the photo's own tilt moves
   *  them when Crop is pressed. */
  get stepTilt(): Mat {
    const { w, h } = this.photoSize!;
    return mul(tiltMatrix(this.cropTilt, w, h), invert(tiltMatrix(photoTilt(this.recipe.frame), w, h))!);
  }

  /** Every jam there was since the screen opened: one taken out of the photo and put
   *  back is what it was. */
  private layerSeen = new Map<string, StepState>();
  private layerQueue = new LatestOnly();
  private cropPlace(c: { rect: Crop; result: boolean; tilt: Tilt }): string {
    return JSON.stringify([this.cropChoice(c), this.turns]);
  }

  setCropSteps(inside: Inside[], done: boolean): void {
    const c = this.cropping;
    if (!c) return;
    const now = $state.snapshot(c.steps ?? this.recipe.steps) as StepState[];
    for (const s of now) this.layerSeen.set(s.uid, s);
    const next = stepsFrom(inside, this.layerSeen, (uid, effect) => ({ uid, effect, seed: randomSeed(), params: {}, enabled: true }));
    const changed = JSON.stringify(next) !== JSON.stringify(now);
    if (changed) c.steps = next;
    if (this.aloft !== null) return; // drawn by the stage; made again as it is let go
    if (changed || (done && c.steps)) this.layerQueue.request(() => this.renderLayers(done));
  }

  holdCropStep(uid: string | null): void {
    if (this.liftThing(uid)) this.layerQueue.request(() => this.renderLayers(uid === null));
  }

  /** The finished picture as the crop screen has it; and once the finger is up, the
   *  one under its frame, for its other tabs. */
  private async renderLayers(done: boolean): Promise<void> {
    const doc = this.doc;
    const c = this.cropping;
    if (!doc || !c) return;
    const place = this.cropPlace(c);
    const aloft = this.aloft;
    const { paper: _p, ...recipe } = this.dto(false, this.cropped());
    this.withoutAloft(recipe);
    const { w, h } = this.target('full');
    try {
      // Empty when a newer one overtook it: asked again, unless that is ours.
      const res = await api.preview(doc.id, recipe, w, h, this.needsExact);
      if (this.cropping !== c) return;
      if (!res) return this.layerQueue.again(() => this.renderLayers(done));
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      if (this.cropping !== c) return URL.revokeObjectURL(url);
      const old = c.made?.url;
      c.made = { url, place };
      if (old) URL.revokeObjectURL(old);
      if (aloft === null && this.aloft === null) this.aloftShown = null;
      if (done && c.result) await this.loadCropPicture(true);
    } catch (e) {
      // Too heavy to show live: the list still works.
      if (this.cropping === c && !(e instanceof TooHeavyError)) this.fail(e);
    }
  }

  /** The finished picture's size, with the crop as it is on the screen. */
  get paperSize(): Size | null {
    const c = this.cropping;
    const p = this.photoSize;
    if (!c || !p) return null;
    const { work_size, scale_back } = this.recipe;
    if (work_size && !scale_back) return this.canvasOf({ crop: c.rect, crop_result: c.result, work_size, frame: frameOf(this.turns, c.tilt, !c.result) });
    const { w, h } = cropRect(c.rect, p.w, p.h);
    return { w, h };
  }

  paperUnit = $state<'in' | 'cm'>(storageGet(UNIT_KEY) === 'cm' ? 'cm' : 'in');
  setPaperUnit(u: 'in' | 'cm'): void {
    this.paperUnit = u;
    storageSet(UNIT_KEY, u);
  }

  setCropTilt(t: Partial<Tilt>): void {
    if (this.cropping) this.cropping.tilt = { ...this.cropping.tilt, ...t };
  }

  async uprightFrom(lines: Line[]): Promise<void> {
    const c = this.cropping;
    const p = this.photoSize;
    if (!c || !p) return;
    const found = await api.upright(frameOf(0, c.tilt, false) ?? {}, p.w, p.h, lines);
    if (this.cropping === c) c.tilt = tiltOf(found);
  }

  /** Whether the crop screen changed anything: its key is lit. */
  get cropChanged(): boolean {
    return !!this.recipe.crop || !!this.recipe.frame || !!this.recipe.paper;
  }

  private cropChoice(c: { rect: Crop; result: boolean; tilt: Tilt }): string {
    return JSON.stringify([c.rect, c.result, c.tilt]);
  }

  /** The picture under the crop frame, once loaded. */
  private get cropUrl(): string | null {
    const c = this.cropping;
    return c ? (c.result ? c.bent : c.photo) : null;
  }

  async startCrop(open?: string): Promise<void> {
    const doc = this.doc;
    if (!doc || this.cropping) return;
    this.endWork();
    if (this.zoomed) this.toggleZoom();
    const { crop, frame } = this.recipe;
    const set = {
      rect: { ...(crop ?? { x: 0, y: 0, w: 1, h: 1 }) },
      // A new crop frames the result, the picture on screen (Phil,
      // 2026-11-25); an existing one, or a tilt alone, keeps its own choice.
      result: crop ? this.cropsResult : frame?.on !== 'photo',
      tilt: tiltOf(frame),
      paper: openedPaper($state.snapshot(this.recipe.paper) as Paper | undefined),
    };
    this.cropping = { ...set, open, photo: null, bent: null, before: this.cropChoice(set), steps: null, made: null };
    this.layerSeen.clear();
    await this.loadCropPicture();
  }

  /** Frame the photo before the steps, or the finished picture. */
  setCropResult(on: boolean): void {
    if (!this.cropping || this.cropping.result === on) return;
    this.cropping.result = on;
    void this.loadCropPicture();
  }

  /**
   * The picture to frame. For the photo: the whole photo, unbent, since
   * the steps run on the crop and cannot be shown outside it. For the
   * result: every step over the whole photo, uncropped. Neither is tilted:
   * the crop screen draws that.
   *
   * The server renders only the newest request for a photo, so one still on
   * its way from the page (a change just before Crop, a turn) can overtake
   * this one, which then comes back empty: it is asked again until it comes.
   */
  private async loadCropPicture(again = false): Promise<void> {
    const doc = this.doc;
    const c = this.cropping;
    if (!doc || !c) return;
    const which = c.result ? 'bent' : 'photo';
    if (c[which] && !again) return;
    const load = ++this.cropLoad;
    // Closed, or a newer picture asked for (a turn, Photo or Result).
    const stale = () => this.cropping !== c || load !== this.cropLoad;
    const { crop: _c, crop_result: _r, work_size: _w, paper: _p, ...rest } = this.dto(false, { ...($state.snapshot(this.recipe) as RecipeState), ...(c.steps ? { steps: $state.snapshot(c.steps) as StepState[] } : {}) });
    const p = this.photoSize!;
    const recipe = {
      // For the result the jams run on the level photo, their masks too.
      ...moveTilted(rest, photoTilt(rest.frame), LEVEL, p),
      ...(c.result && _w ? { work_size: _w } : {}),
      frame: frameOf(this.turns, LEVEL, false),
    };
    const { w, h } = this.target('full');
    try {
      const ask = () =>
        which === 'bent'
          ? api.preview(doc.id, recipe, w, h, this.needsExact)
          : api.preview(doc.id, recipe, w, h, false, undefined, true);
      let res = await ask();
      while (!res) {
        await new Promise((r) => setTimeout(r, 50));
        if (stale()) return;
        res = await ask();
      }
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      if (!stale()) {
        const old = c[which];
        c[which] = url;
        if (old) URL.revokeObjectURL(old);
        this.dropSpin();
      } else URL.revokeObjectURL(url);
    } catch (e) {
      if (stale()) return;
      // Too heavy to show the result live: the frame can still be set.
      if (!(e instanceof TooHeavyError)) this.cancelCrop();
      this.fail(e);
    }
  }

  /** Counts the crop screen's pictures asked for: only the last is used. */
  private cropLoad = 0;

  setCropRect(r: Crop): void {
    if (this.cropping) this.cropping.rect = r;
  }

  /**
   * A quarter turn of the photo (Crop's Turn left and Turn right, from
   * photoRx 0.17.0): the setlist's `[frame] turns`, with the crop (and the
   * frame being set), every mask and every pull moved along, so each still
   * covers what it did. One undo step. The picture under the crop frame is
   * fetched again; until it comes, the last one is drawn turned
   * (`cropSpin`). Not while smushed: the smushed picture was made the
   * other way up, and the crop is locked then too.
   */
  turnPhoto(dir: TurnDir): void {
    if (!this.doc || this.recipe.smush) return;
    this.quarter(dir);
    this.changed();
    if (this.cropping) void this.loadCropPicture();
  }

  /** Crop's Reset: the photo as it came. The crop and the tilts go when Crop
   *  is pressed, a turn at once, as it was made. */
  resetCrop(): void {
    this.unturn();
    this.setCropTilt(LEVEL);
    this.setCropRect({ x: 0, y: 0, w: 1, h: 1 });
    this.setCropPaper(noPaper());
  }

  /** The photo upright again, by the shorter way round. One undo step. */
  private unturn(): void {
    const n = this.turns;
    if (!this.doc || this.recipe.smush || !n) return;
    if (n === 3) this.quarter(1);
    else for (let i = 0; i < n; i++) this.quarter(-1);
    this.changed();
    if (this.cropping) void this.loadCropPicture();
  }

  private quarter(dir: TurnDir): void {
    const size = this.photoSize!; // before it turns
    const frame = turnFrame(this.recipe.frame, dir);
    if (frame) this.recipe.frame = frame;
    else delete this.recipe.frame;
    if (this.recipe.crop) this.recipe.crop = turnRect(this.recipe.crop, dir);
    Object.assign(this.recipe, turnLists(listsOf($state.snapshot(this.recipe) as RecipeState), dir, size));
    this.recipe.steps = turnSteps($state.snapshot(this.recipe.steps) as StepState[], dir, size);
    // Groups are optional in the state: none means none to turn.
    if (this.recipe.groups?.length) {
      this.recipe.groups = turnGroups($state.snapshot(this.recipe.groups) as AnyGroup[], dir, size);
    }
    for (const s of turnSteps([...this.layerSeen.values()], dir, size)) this.layerSeen.set(s.uid, s);
    const c = this.cropping;
    if (c) {
      if (c.steps) c.steps = turnSteps($state.snapshot(c.steps) as StepState[], dir, size);
      c.rect = turnRect(c.rect, dir);
      c.tilt = turnTilt(c.tilt, dir);
      // The pictures were the other way up: the shown one spins until
      // its turned copy comes.
      const shown = this.cropUrl;
      for (const k of ['photo', 'bent'] as const) {
        if (c[k] && c[k] !== shown) URL.revokeObjectURL(c[k]!);
        c[k] = null;
      }
      if (shown) this.cropSpin = { url: shown, deg: dir * 90 };
      else if (this.cropSpin) this.cropSpin.deg += dir * 90; // turned again before it came
    }
  }

  /** The last picture under the crop frame, drawn turned while the turned one comes. */
  cropSpin = $state<{ url: string; deg: number } | null>(null);

  /** Close the crop screen, letting go of its pictures but for `keep`. */
  private endCrop(keep?: string): void {
    const c = this.cropping;
    for (const url of [c?.photo, c?.bent, c?.made?.url]) if (url && url !== keep) URL.revokeObjectURL(url);
    this.dropSpin(keep);
    this.cropping = null;
    this.landThing();
  }

  /** Done spinning: the turned picture is here, or the crop ended. */
  private dropSpin(keep?: string): void {
    if (this.cropSpin && this.cropSpin.url !== keep) URL.revokeObjectURL(this.cropSpin.url);
    this.cropSpin = null;
  }

  /** The crop screen changed something: Cancel asks first. A frame set right by
   *  less than a pixel or two as it opened is no change. */
  get cropDirty(): boolean {
    const c = this.cropping;
    if (!c) return false;
    // Against the setlist as it is: a quarter turn is in it at once, and Undo's.
    const { crop, frame } = this.recipe;
    const rect = crop ?? { x: 0, y: 0, w: 1, h: 1 };
    const moved = (['x', 'y', 'w', 'h'] as const).some((k) => Math.abs(c.rect[k] - rect[k]) > 0.002);
    const [, result] = JSON.parse(c.before) as [Crop, boolean, Tilt];
    const stepped = !!c.steps && JSON.stringify(c.steps) !== JSON.stringify(this.recipe.steps);
    return moved || stepped || !samePaper($state.snapshot(c.paper) as Paper, this.recipe.paper) || c.result !== result || JSON.stringify(c.tilt) !== JSON.stringify(tiltOf(frame));
  }

  cancelCrop(): void {
    this.endCrop();
    this.catchUp();
  }

  /**
   * Render again if the picture on screen is behind. The crop screen's own
   * request makes the server drop a turn's render (the newest wins), and a
   * photo shown whole has no exact render to follow it: without this it
   * stayed the old way up until the next change.
   */
  private catchUp(): void {
    if (this.imageRevision < this.revision) this.render('full');
  }

  /** The setlist as the crop screen has it, but for the canvas: with the frame as it
   *  opened, its crop and tilts are left as they are. When the photo itself is tilted
   *  anew, what lies on it moves with it. */
  private cropped(): RecipeState {
    const c = this.cropping!;
    const d = this.photoSize!;
    const r = $state.snapshot(this.recipe) as RecipeState;
    if (c.steps) r.steps = $state.snapshot(c.steps) as StepState[];
    if (this.cropChoice(c) === c.before) return r;
    const px = cropRect(c.rect, d.w, d.h);
    const whole = px.w === d.w && px.h === d.h;
    // Shares rounded to 6 places: plenty for 100 megapixels, and a tidy recipe.
    const r6 = (v: number) => Math.round(v * 1e6) / 1e6;
    if (whole) delete r.crop;
    else r.crop = { x: r6(c.rect.x), y: r6(c.rect.y), w: r6(c.rect.w), h: r6(c.rect.h) };
    if (!whole && c.result) r.crop_result = true;
    else delete r.crop_result;
    const frame = frameOf(this.turns, $state.snapshot(c.tilt), !c.result);
    const moved = moveTilted(r, photoTilt(r.frame), photoTilt(frame), d);
    if (frame) moved.frame = frame;
    else delete moved.frame;
    return moved;
  }

  /**
   * Apply the frame (the whole photo removes the crop), the tilts and the
   * canvas. One undo
   * step.
   */
  applyCrop(): void {
    const c = this.cropping;
    const d = this.photoSize;
    if (!c || !d) return this.endCrop();
    const px = cropRect(c.rect, d.w, d.h);
    const next = this.cropped();
    const framed = JSON.stringify(next) !== this.snapshot();
    // The canvas alone: the picture on the stage stays right.
    const cut = framed || this.imageRevision < this.revision ? this.cropCut(px) : null;
    const paper = tidyPaper($state.snapshot(c.paper) as Paper);
    const papered = !samePaper(paper, this.recipe.paper);
    this.endCrop(cut?.url);
    if (framed) this.recipe = next;
    if (papered) {
      if (paper) this.recipe.paper = paper;
      else delete this.recipe.paper;
    }
    if (framed || papered) this.changed();
    else this.catchUp(); // the turn alone
    // A render is on its way, for the crop or for a turn made on its screen
    // (none is, when the picture was seen before).
    const canvas = this.canvasSize;
    if (cut && canvas && this.queue.busy && this.imageRevision < this.revision) {
      this.setJustCropped({ ...cut, canvas, rev: this.revision });
    } else if (cut) URL.revokeObjectURL(cut.url);
  }

  /** The picture under the crop frame, to be cut to `crop`: tilted by the page,
   *  and turned by it too, if the turned one has not come. */
  private cropCut(crop: Rect): Pick<JustCropped, 'url' | 'size' | 'matrix' | 'crop'> | null {
    const p = this.photoSize;
    if (!p) return null;
    const shown = this.cropPicture;
    if (!shown) return null;
    const size = turnedSize(p.w, p.h, shown.spin % 2);
    const as = shown.spin || !isLevel(this.cropTilt);
    return { url: shown.url, size, matrix: as ? mul(tiltMatrix(this.cropTilt, p.w, p.h), spinMatrix(shown.spin, size)) : null, crop };
  }

  private setJustCropped(s: JustCropped | null): void {
    if (this.justCropped) URL.revokeObjectURL(this.justCropped.url);
    this.justCropped = s;
  }

  /** Choose the work size (none: full). Undoable, like any recipe change. */
  setWorkSize(n: number | null): void {
    if ((this.recipe.work_size ?? null) === n) return;
    if (n === null) delete this.recipe.work_size;
    else this.recipe.work_size = n;
    this.changed();
  }

  setScaleBack(on: boolean): void {
    if (on) this.recipe.scale_back = true;
    else delete this.recipe.scale_back;
    this.changed();
  }

  get zoomed(): boolean {
    return isZoomed(this.view);
  }

  /** What is on screen is exactly the export: an exact render, or a current patch when zoomed. */
  get exact(): boolean {
    if (this.zoomed) return this.crop !== null && this.crop.rev >= this.imageRevision;
    return this.baseQuality === 'exact';
  }

  /**
   * Move or zoom the preview. Zoomed in, a sharp patch of what is on
   * screen is asked for once the view holds still; back at fit, the whole
   * picture settles as it would after a change.
   */
  setView(v: View): void {
    const g = this.geometry;
    if (!g) return;
    const was = this.zoomed;
    this.view = clampView(v, g);
    clearTimeout(this.viewTimer);
    // The zoom prefetch: a pan or a zoom stops the background tiles; they
    // start again from the new middle once the screen is sharp. A zoom
    // keeps the pieces at least as sharp as it needs (all of them, from
    // 100% up).
    this.stopPrefetch();
    const tg = this.tileGrid();
    if (tg) this.keepPieces((p) => (p.level ?? 0) >= tg.level * LEVEL_SLACK);
    if (this.zoomed) {
      this.viewTimer = setTimeout(() => this.requestCrop(), VIEW_SETTLE_MS);
    } else if (was) {
      this.dropCrops();
      const want = this.needsExact ? 'exact' : 'full';
      const current = this.imageRevision === this.revision;
      if (!current || (this.baseQuality !== 'exact' && this.baseQuality !== want)) this.render(want);
    }
  }

  /** The lens standing on the photo (Lens.svelte), as shares of the picture;
   *  null while it is away. */
  lens = $state.raw<Point | null>(null);
  /** Where it was last, for the next time. */
  private lensLast: Point = { x: 0.5, y: 0.5 };

  /** Hold the zoom key: take the lens out, where it was last. */
  openLens(): void {
    if (this.doc) this.lens ??= this.lensLast;
  }

  /** The zoom key while it is out: put it away. */
  closeLens(): void {
    if (this.lens) this.lensLast = this.lens;
    this.lens = null;
  }

  /** What the lens asks for a part of: the setlist as the stage shows it. */
  get stageRecipe(): RecipeDto {
    return this.stageDto();
  }

  /** The magnifier, a double tap or the Z key: fit to 100% and back, about `p` (default: the middle). */
  toggleZoom(p?: Point): void {
    const g = this.geometry;
    if (g) this.setView(toggle(this.view, p ?? { x: g.box.w / 2, y: g.box.h / 2 }, g));
  }

  /**
   * The part of the photo on screen and the device-pixel box for its
   * patch, when zoomed; or `part` of the screen, at the same scale (the
   * gap a pan left, for the zoom prefetch).
   */
  private cropTarget(part?: Rect): { crop: Rect; w: number; h: number } | null {
    const g = this.geometry;
    if (!g || !this.zoomed) return null;
    const { crop, screen } = visible(this.view, g);
    // Only the canvas's border is in sight, which the page draws.
    if (crop.w <= 0 || crop.h <= 0) return null;
    const max = this.config?.max_preview_side ?? 4096;
    const ratio = Math.min(this.box.dpr, 3);
    const side = (css: number) => Math.min(max, Math.max(16, Math.round(css * ratio)));
    if (!part) return { crop, w: side(screen.w), h: side(screen.h) };
    return { crop: part, w: side((screen.w * part.w) / crop.w), h: side((screen.h * part.h) / crop.h) };
  }

  /** Screen pixels per picture pixel a patch target gives (at most 1). */
  private targetLevel(t: { crop: Rect; w: number; h: number }): number {
    const c = this.stageSize;
    if (!c || t.crop.w <= 0 || t.crop.h <= 0) return 0;
    return levelOf(Math.min(t.w / (t.crop.w * c.w), t.h / (t.crop.h * c.h)));
  }

  /** Ask for the sharp, exact patch covering the zoomed view. */
  private requestCrop(): void {
    clearTimeout(this.viewTimer);
    const doc = this.doc;
    let t = this.cropTarget();
    if (!doc || !t) return;
    if (this.comparing) void this.loadOriginalCrop();
    const recipe = this.stageDto();
    // The zoom prefetch: with pieces of this edit on screen already (after
    // a pan), only the part still missing is asked for; none, and the
    // background tiles go on.
    const made = JSON.stringify(recipe);
    const tg = this.tileGrid();
    if (tg && !this.comparing) {
      const missing = gap(tg, t.crop, this.madeRects(tg, made));
      if (!missing) {
        if (this.crop && this.crop.recipe === made && this.crop.rev < this.revision) {
          this.crop = { ...this.crop, rev: this.revision };
        }
        this.schedulePrefetch();
        return;
      }
      t = this.cropTarget(missing) ?? t;
    }
    const key = JSON.stringify([doc.id, t, recipe]);
    if (key === this.cropKey) {
      // The same picture was asked for already: a change that ended where
      // it began (a slider let go on its old value, a switch flipped
      // back). A new revision still came, and the stage hides a crop older
      // than the picture, so the one on screen is marked current again;
      // one still on its way is marked when it lands (runCrop). Before,
      // the view stayed soft until the next real change. (Found and fixed
      // in photoRx 0.10.0, whose copy of this code had the same bug.)
      if (this.crop && this.shownCropKey === key && this.crop.rev < this.revision) {
        this.crop = { ...this.crop, rev: this.revision };
      }
      return;
    }
    this.cropKey = key;
    const rev = this.revision;
    this.busy = true;
    // The screen comes first: the server lets the newest zoomed request
    // win, so no tile may follow this one until it lands (startPrefetch
    // waits for the queue).
    this.stopPrefetch();
    const target = t;
    const jams = this.jamsSent();
    this.cropQueue.request(() => this.runCrop(doc, recipe, target, rev, key, jams));
  }

  /** The request the sharp crop on screen answers (see requestCrop). */
  private shownCropKey = '';

  private async runCrop(
    doc: DocInfo,
    recipe: RecipeDto,
    t: { crop: Rect; w: number; h: number },
    rev: number,
    key: string,
    jams: JamName[],
  ): Promise<void> {
    try {
      const res = await api.preview(doc.id, recipe, t.w, t.h, true, t.crop);
      if (!res?.crop || this.doc?.id !== doc.id) return;
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      // The recipe is still exactly what this crop shows (changes since,
      // if any, came back to it): it stands for the newest revision.
      if (JSON.stringify(this.stageDto()) === JSON.stringify(recipe)) rev = Math.max(rev, this.revision);
      // Zoomed out meanwhile, or a newer change is already on screen.
      if (!this.zoomed || rev < this.imageRevision || this.doc?.id !== doc.id) {
        URL.revokeObjectURL(url);
        return;
      }
      // The canvas it was cut from: the recipe may have changed since.
      const size = this.canvasOf(recipe);
      if (!size) return;
      this.shownCropKey = key;
      const made = JSON.stringify(recipe);
      const next: Patch = { url, rect: fractions(res.crop, size), rev, level: this.targetLevel(t), recipe: made, canvas: size };
      // The zoom prefetch: the patch it replaces, of the same edit and
      // sharp enough, stays as a piece (a pan's gap covers only part of
      // the screen).
      const old = this.crop;
      const tg = this.tileGrid();
      if (old && tg && old.recipe === made && (old.level ?? 0) >= tg.level * LEVEL_SLACK) {
        this.pieceCache.set(`patch-${++this.pieceSerial}`, old);
        this.crop = next;
        this.syncPieces();
      } else {
        this.setPatch('crop', next);
      }
      this.settleHeld();
      this.renderMs = res.ms;
      this.lastRender = { ms: res.ms, exact: true, heavy: false, remembered: false, jams, times: res.jams, id: res.id };
      this.heavy = null;
      // The screen is sharp: the tiles around it follow, if nothing moves.
      if (this.zoomed && made === JSON.stringify(this.stageDto())) this.schedulePrefetch();
    } catch (e) {
      this.cropKey = '';
      if (e instanceof TooHeavyError) this.stopped(e, true, jams);
      else this.fail(e);
    }
  }

  /** The original's patch, for comparing while zoomed. */
  private async loadOriginalCrop(): Promise<void> {
    const doc = this.doc;
    const t = this.cropTarget();
    if (!doc || !t) return;
    const key = JSON.stringify([doc.id, t, this.stagePlace]);
    if (key === this.originalCropKey) return;
    this.originalCropKey = key;
    try {
      const recipe = this.stageDto();
      const canvas = this.canvasOf(recipe);
      const res = await api.preview(doc.id, recipe, t.w, t.h, false, t.crop, true);
      if (!res?.crop || this.originalCropKey !== key || !canvas) return;
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      this.setPatch('originalCrop', { url, rect: fractions(res.crop, canvas), rev: 0, canvas });
    } catch (e) {
      this.originalCropKey = '';
      this.fail(e);
    }
  }

  private setPatch(which: 'crop' | 'originalCrop', patch: Patch | null): void {
    const old = this[which];
    if (old) URL.revokeObjectURL(old.url);
    this[which] = patch;
  }

  private dropCrops(): void {
    clearTimeout(this.viewTimer);
    this.stopPrefetch();
    this.pieceCache.clear();
    this.syncPieces();
    this.setPatch('crop', null);
    this.setPatch('originalCrop', null);
    this.cropKey = '';
    this.originalCropKey = '';
  }

  private idle(): void {
    // The mask tools' fetches too: a color cannot be tapped before its picture
    // is here, so the working line says that it is on its way.
    this.busy = [this.queue, this.cropQueue, this.pictureQueue, this.edgeQueue, this.cutQueue].some((q) => q.busy);
  }

  // -------------------------------------------------------------------------
  // The zoom prefetch (0.11.1, as photoRx 0.17.0's; its
  // docs/briefs/zoom-prefetch.md). Zoomed in, the picture is cut into map
  // tiles (rx-ui's `tiles`); once the screen is sharp and nothing moves,
  // the tiles around it are made in the background, one at a time, on
  // screen first, then nearest first, out to half a screen each side. Any
  // edit, pan or zoom stops them. Tiles and replaced patches of the
  // current edit are kept as pieces, drawn under the patch, so a pan shows
  // them at once. Each tile is an ordinary zoomed preview request, cut
  // from the full render the server keeps, so after the first it is a
  // crop and a JPEG, not a render.

  /** Sharp pieces around the zoomed view, drawn under the patch. */
  pieces = $state.raw<Patch[]>([]);
  private pieceCache = new Cache<Patch>(PIECES_MAX, (p) => URL.revokeObjectURL(p.url));
  private pieceSerial = 0;
  private background = new Background();
  private prefetchTimer: ReturnType<typeof setTimeout> | undefined;
  /** When the last edit was rendered while zoomed (performance.now). */
  private editedAt = -Infinity;

  /** The tile grid at the zoom shown, when zoomed. */
  private tileGrid(): Grid | null {
    const g = this.geometry;
    const c = this.stageSize;
    if (!PREFETCH || !g || !c || !this.zoomed) return null;
    // Screen pixels per picture pixel, as cropTarget sizes a patch.
    const ratio = Math.min(this.box.dpr, 3);
    return grid(c, levelOf((this.view.z / g.z100) * (ratio / this.box.dpr)));
  }

  /** Where the pieces of edit `made` sharp enough for `tg` are, the patch included. */
  private madeRects(tg: Grid, made: string): Rect[] {
    const ok = (p: Patch | null): p is Patch => !!p && p.recipe === made && (p.level ?? 0) >= tg.level * LEVEL_SLACK;
    const out = this.pieceCache
      .values()
      .filter(ok)
      .map((p) => p.rect);
    if (ok(this.crop)) out.push(this.crop.rect);
    return out;
  }

  /** Keep only the pieces `keep` accepts. */
  private keepPieces(keep: (p: Patch) => boolean): void {
    const n = this.pieceCache.size;
    this.pieceCache.filter(keep);
    if (this.pieceCache.size !== n) this.syncPieces();
  }

  private syncPieces(): void {
    this.pieces = this.pieceCache.values();
  }

  private stopPrefetch(): void {
    clearTimeout(this.prefetchTimer);
    this.background.stop();
  }

  private schedulePrefetch(): void {
    this.stopPrefetch();
    if (!PREFETCH) return;
    const wait = PREFETCH_AFTER_EDIT_MS - (performance.now() - this.editedAt);
    if (wait <= 0) this.startPrefetch();
    else this.prefetchTimer = setTimeout(() => this.startPrefetch(), wait);
  }

  private startPrefetch(): void {
    const doc = this.doc;
    const tg = this.tileGrid();
    // Not while the screen's own patch is on its way: on the server the
    // newest zoomed request wins, so a tile would cancel it (it lands and
    // schedules the tiles again).
    if (!doc || !tg || this.comparing || this.cropQueue.busy) return;
    const id = doc.id;
    const recipe = this.stageDto();
    const made = JSON.stringify(recipe);
    // Each tile is asked for once a run: one the server answers with a
    // slightly different rectangle is not asked for again and again.
    const tried = new Set<string>();
    this.background.run(() => {
      // Pulled after each tile, so the order follows what is made by
      // then. An edit, pan or zoom stops the run, so the recipe and the
      // grid stay right for it.
      const view = this.cropTarget()?.crop;
      if (!view || this.doc?.id !== id) return null;
      const next = around(tg, view, this.madeRects(tg, made)).find((c) => !tried.has(c.key));
      if (!next) return null;
      tried.add(next.key);
      const size = pixels(tg, next);
      return async (signal) => {
        const res = await api.preview(id, recipe, size.w, size.h, true, next.rect, false, signal);
        // Null: a newer zoomed request took over on the server.
        if (!res?.crop || signal.aborted || this.doc?.id !== id) return;
        const canvas = this.stageSize;
        if (!canvas) return;
        const url = URL.createObjectURL(res.blob);
        await preload(url);
        if (signal.aborted) {
          URL.revokeObjectURL(url);
          return;
        }
        this.pieceCache.set(next.key, { url, rect: fractions(res.crop, canvas), rev: this.revision, level: tg.level, recipe: made, canvas });
        this.syncPieces();
      };
    });
  }

  /** Device-pixel box to render for; `fast` uses CSS pixels (smaller on phones). */
  private target(quality: 'fast' | 'full'): { w: number; h: number } {
    const max = this.config?.max_preview_side ?? 4096;
    const ratio = quality === 'fast' ? 1 : Math.min(this.box.dpr, 3);
    return {
      w: Math.min(max, Math.max(64, Math.round(this.box.w * ratio))),
      h: Math.min(max, Math.max(64, Math.round(this.box.h * ratio))),
    };
  }

  /**
   * Schedule a render. A `fast` render is followed, once things are idle
   * for IDLE_MS, by a `full` one at device resolution (when that differs).
   */
  render(quality: 'fast' | 'full' | 'exact', settle = EXACT_IDLE_MS): void {
    const doc = this.doc;
    if (!doc) return;
    clearTimeout(this.idleTimer);
    // Zoomed in, settling means a sharp exact patch of what is on screen.
    if (quality === 'exact' && this.zoomed) return this.requestCrop();
    const recipe = this.stageDto();
    if (this.zoomed) {
      // The zoom prefetch: an edit stops the background tiles, and those
      // made show the edit before it.
      this.stopPrefetch();
      this.editedAt = performance.now();
      const made = JSON.stringify(recipe);
      this.keepPieces((p) => p.recipe === made);
    }
    this.renderedBox = this.box;
    this.refreshCuts();
    // A picture seen before (a step switched off and on again) is shown
    // at once, already exact: nothing to render.
    if (!this.zoomed && this.needsExact && this.showRemembered(doc.id, recipe)) return;
    const exact = quality === 'exact';
    const { w, h } = this.target(exact ? 'full' : quality);
    const rev = this.revision;
    // A canvas no larger than the preview (a small work size) is shown
    // whole, unshrunk: that is already exactly the export.
    const c = this.stageSize;
    const whole = !!c && c.w <= w && c.h <= h;
    // The progress line shows while it works; no message, since settling
    // to exact happens after every change.
    this.busy = true;
    const jams = this.jamsSent();
    this.queue.request(() => this.runPreview(doc.id, recipe, w, h, quality, rev, jams, whole));
    this.refreshPictures();
    if (!exact && this.zoomed) {
      // The whole picture stays approximate behind the patch.
      this.idleTimer = setTimeout(() => this.requestCrop(), EXACT_IDLE_MS);
    } else if (!exact && this.needsExact && !whole) {
      // Approximate while things change; exact once they stop.
      this.idleTimer = setTimeout(() => this.render('exact'), settle);
    } else if (quality === 'fast' && this.box.dpr > 1) {
      this.idleTimer = setTimeout(() => this.render('full'), IDLE_MS);
    }
    if (this.comparing) void this.loadOriginal();
  }

  private async runPreview(
    docId: string,
    recipe: RecipeDto,
    w: number,
    h: number,
    quality: 'fast' | 'full' | 'exact',
    rev: number,
    jams: JamName[],
    whole = false,
  ): Promise<void> {
    try {
      const res = await api.preview(docId, recipe, w, h, quality === 'exact');
      if (!res || this.doc?.id !== docId) return; // superseded or switched photo
      // A newer picture is already showing (one remembered, below).
      if (rev < this.imageRevision) return;
      // A render without some picture is not the setlist's picture: not
      // kept, so it never stands in once the picture is back.
      this.notePictures(res.missing);
      this.noteSounds(res.missingSounds);
      const exact = quality === 'exact' || whole;
      const made: Render = { ms: res.ms, exact, heavy: false, remembered: false, jams, times: res.jams, id: res.id };
      if (exact && !res.missing.length && !res.missingSounds.length) {
        this.results.put(this.resultKey(docId, recipe), res.blob);
        this.madeBy.set(res.blob, made);
      }
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      this.setImage(url, this.canvasOf(recipe), rev);
      this.imageRevision = rev;
      this.settleHeld();
      this.renderMs = res.ms;
      this.lastRender = made;
      if (!exact) this.lastLive = { ms: res.ms, w: res.width, h: res.height };
      this.remembered = false;
      this.baseQuality = whole ? 'exact' : quality;
      this.heavy = null;
      this.error = null;
    } catch (e) {
      // Too heavy is not an error: keep the last image and say so.
      if (e instanceof TooHeavyError) this.stopped(e, quality === 'exact', jams);
      else this.fail(e);
      // No render is coming for the crop: back to the last one.
      if (this.justCropped && rev >= this.justCropped.rev) this.setJustCropped(null);
    }
  }

  /** A render ran over its time limit. */
  private stopped(e: TooHeavyError, exact: boolean, jams: JamName[]): void {
    this.heavy = e.message;
    this.lastRender = { ms: e.ms, exact, heavy: true, remembered: false, jams, times: e.jams, id: e.id };
  }

  /**
   * What decides an exact picture of the whole view: the photo, the size
   * it is rendered at, and the recipe (with its framing and masks).
   */
  private resultKey(docId: string, recipe: RecipeDto): string {
    const { w, h } = this.target('full');
    return JSON.stringify([docId, w, h, recipe]);
  }

  /** Show a remembered exact picture of `recipe`, if there is one. */
  private showRemembered(docId: string, recipe: RecipeDto): boolean {
    const blob = this.results.get(this.resultKey(docId, recipe));
    if (!blob) return false;
    this.setImage(URL.createObjectURL(blob), this.canvasOf(recipe), this.revision);
    this.imageRevision = this.revision;
    this.settleHeld();
    this.baseQuality = 'exact';
    this.remembered = true;
    // The same jams, by the names and places they have now.
    const made = this.madeBy.get(blob);
    this.lastRender = made ? { ...made, remembered: true, jams: this.jamsSent() } : null;
    this.heavy = null;
    this.error = null;
    this.refreshPictures();
    if (this.comparing) void this.loadOriginal();
    return true;
  }

  /** Start or stop showing the original. */
  compare(on: boolean): void {
    this.comparing = on;
    if (on) {
      // The zoom prefetch: the original's patch first; tiles are the edit's.
      this.stopPrefetch();
      void this.loadOriginal();
      if (this.zoomed) void this.loadOriginalCrop();
    } else if (this.zoomed) {
      this.schedulePrefetch();
    }
  }

  private async loadOriginal(): Promise<void> {
    const doc = this.doc;
    if (!doc) return;
    const { w, h } = this.target('full');
    const key = JSON.stringify([doc.id, w, h, this.stagePlace]);
    if (key === this.originalKey) return;
    this.originalKey = key;
    try {
      const recipe = this.stageDto();
      const res = await api.preview(doc.id, recipe, w, h, false, undefined, true);
      if (!res || this.originalKey !== key) return;
      const url = URL.createObjectURL(res.blob);
      await preload(url);
      this.setOriginal(url, key, this.canvasOf(recipe));
    } catch (e) {
      this.originalKey = '';
      this.fail(e);
    }
  }

  /** Show a render: of a canvas this size, at this revision. */
  private setImage(url: string | null, canvas: Size | null = null, rev = Infinity): void {
    if (this.imageUrl) URL.revokeObjectURL(this.imageUrl);
    this.imageUrl = url;
    this.imageCanvas = canvas;
    if (this.justCropped && rev >= this.justCropped.rev) this.setJustCropped(null);
    // The photo's own render is here: the stand-in steps aside, and the
    // render sharpens in if the stand-in had time to go soft.
    if (url && this.standIn) {
      this.sharpenUrl = performance.now() - this.standInAt >= DELAY_MS ? url : null;
      this.setStandIn(null);
    }
  }

  private setOriginal(url: string | null, key: string, canvas: Size | null = null): void {
    if (this.originalUrl) URL.revokeObjectURL(this.originalUrl);
    this.originalUrl = url;
    this.originalCanvas = canvas;
    this.originalKey = key;
  }

  // -------------------------------------------------------------------------
  // Export

  /** Stem used for recipe file names: `photo.jpg` -> `photo-glitch`. */
  private stem(): string {
    const name = this.doc?.name ?? 'glitch';
    return `${name.replace(/\.[^.]*$/, '')}-glitch`;
  }

  /** What the export pill says once the jams are done (D-85). */
  private encodeLabel(opts: ExportOptions): string {
    if (opts.project) return 'Packing the project';
    return opts.format === 'avif' ? 'Encoding AVIF (slow)' : `Encoding ${opts.format.toUpperCase()}`;
  }

  /** What the export pill says now. */
  exportLabel(): string {
    const r = this.exportRun;
    if (!r) return '';
    if (r.stage === 'encode') return r.encodeLabel;
    return r.total ? `Jam ${Math.min(r.done + 1, r.total)} of ${r.total}` : 'Rendering';
  }

  /**
   * Run one export with progress and cancel (D-85). `go` gets the export's
   * id for the server, and `live`, false once the user cancelled: check it
   * before doing anything with the result. Errors after a cancel are
   * nobody's business; others show as usual.
   */
  private async exporting(opts: ExportOptions, go: (job: string, live: () => boolean) => Promise<void>): Promise<void> {
    if (this.exportRun) {
      this.flash('An export is already running');
      return;
    }
    const id = exportId();
    this.exportSnap = this.snapshot();
    this.exportRun = { id, stage: 'render', done: 0, total: 0, encodeLabel: this.encodeLabel(opts) };
    this.exportNote = null;
    const live = () => this.exportRun?.id === id;
    // Ask how far it has got four times a second; one answer at a time.
    let asking = false;
    const timer = setInterval(async () => {
      if (asking) return;
      asking = true;
      try {
        const p = await api.exportProgress(id);
        if (p && this.exportRun?.id === id) Object.assign(this.exportRun, p);
      } catch {
        // A missed answer only delays the bar.
      } finally {
        asking = false;
      }
    }, 250);
    try {
      await go(id, live);
    } catch (e) {
      if (live()) this.fail(e);
    } finally {
      clearInterval(timer);
      if (live()) this.exportRun = null;
    }
  }

  /** Stop the export under way: the pill goes at once, and nothing is saved. */
  cancelExport(): void {
    const r = this.exportRun;
    if (!r) return;
    this.exportRun = null;
    api.cancelExport(r.id).catch(() => {
      // The server may have finished already; nothing to undo then.
    });
  }

  /** How an export ended, in the pill for a few seconds. */
  private exported(note: string): void {
    this.markSaved(this.exportSnap);
    this.exportNote = note;
    clearTimeout(this.exportNoteTimer);
    this.exportNoteTimer = setTimeout(() => (this.exportNote = null), 4000);
  }

  async download(opts: ExportOptions): Promise<void> {
    const doc = this.doc;
    if (!doc || !(await this.current())) return;
    await this.exporting(opts, async (job, live) => {
      const link = await api.exportLink(doc.id, this.saved(opts.project), opts, job);
      if (!live()) return;
      // A phone that can share it gets the share sheet; a phone that
      // cannot (plain HTTP, D-92) gets the viewer, as a download would open
      // the file in place with only a swipe back; anything else downloads
      // the link, named by the server.
      if (api.shareFiles(new File([], link.name, { type: api.mimeOf(opts) }))) {
        const file = await api.fetchLink(link);
        if (live()) this.hold(file);
      } else if (api.touch()) {
        this.hold(link);
      } else if (this.desktop) {
        if (await delivery.save(link)) this.markSaved(this.exportSnap);
      } else {
        api.follow(link);
        this.exported(`Downloaded ${link.name}`);
      }
    });
  }

  /** A finished export waits for a tap (a phone); it is saved after that. */
  private hold(file: File | api.DownloadLink): void {
    this.ready = file;
    this.readySnap = this.exportSnap;
  }

  /** The waiting export was shared or downloaded. */
  taken(): void {
    this.markSaved(this.readySnap);
  }

  /** Desktop app: the system's Save dialog, then a full-resolution render. */
  async saveAs(opts: ExportOptions, withRecipe: boolean): Promise<void> {
    const doc = this.doc;
    if (!doc || !(await this.current())) return;
    await this.exporting(opts, async (job, live) => {
      const r = await api.saveAs(doc.id, this.saved(opts.project), opts, withRecipe, job);
      if (r && live()) {
        const names = r.saved.map((p) => p.split('/').pop());
        this.exported(`Saved ${names.join(', ')}`);
        if (r.skipped.length) this.flash(r.skipped.join('; '));
      }
    });
  }

  /**
   * Whether this page is the one the server serves now. A page left open
   * across a server update runs its old code against the new server and
   * can misread its answers: on 2026-12-01 an old page asked about a taken
   * .jpg as if it were a .glrx. So before anything is saved or downloaded,
   * a page that is out of date stops and asks for a reload instead.
   */
  private async current(): Promise<boolean> {
    if (__GLITCHRX_BUILD__ === 'dev') return true;
    let build: string | undefined;
    try {
      build = (await api.getConfig()).build;
    } catch {
      // The server cannot answer: the export itself will say so.
      return true;
    }
    if (!build || build === __GLITCHRX_BUILD__) return true;
    this.fail(new Error('glitchRx was updated on the server since this page opened. Reload the page, then save again. Nothing was saved.'));
    return false;
  }

  /** Ask what to do about a taken name (D-93); null is Cancel. */
  private whenTaken(e: TakenError, project: boolean): Promise<'replace' | 'keep_both' | null> {
    return new Promise((resolve) => {
      this.askTaken = {
        file: e.file,
        replaceable: e.replaceable,
        project,
        answer: (a) => {
          this.askTaken = null;
          resolve(a);
        },
      };
    });
  }

  /**
   * Run a save, and while its name is taken, ask and run it again with the
   * answer (D-93). Returns the options it went through with, and what it
   * gave back; null when cancelled.
   */
  private async askingIfTaken<T>(opts: ExportOptions, run: (o: ExportOptions) => Promise<T>): Promise<[ExportOptions, T] | null> {
    for (;;) {
      try {
        return [opts, await run(opts)];
      } catch (e) {
        if (!(e instanceof TakenError)) throw e;
        const answer = await this.whenTaken(e, !!opts.project);
        if (!answer) return null;
        opts = { ...opts, taken: answer };
      }
    }
  }

  /**
   * Save next to the original. The name is checked first, so a taken one
   * is asked about before the export starts; asked again only if the file
   * appears while it renders.
   */
  async saveOnServer(opts: ExportOptions, withRecipe: boolean): Promise<void> {
    const doc = this.doc;
    if (!doc || !(await this.current())) return;
    let checked: [ExportOptions, string[]] | null;
    try {
      checked = await this.askingIfTaken(opts, (o) => api.saveOnServer(doc.id, this.saved(o.project), o, withRecipe, undefined, true));
    } catch (e) {
      this.fail(e);
      return;
    }
    if (!checked) return;
    await this.exporting(checked[0], async (job, live) => {
      const done = await this.askingIfTaken(checked[0], (o) => api.saveOnServer(doc.id, this.saved(o.project), o, withRecipe, job));
      if (done && live()) this.exported(`Saved ${done[1].join(', ')}`);
    });
  }

  /**
   * Save over the file this photo was last saved to (D-96), with the
   * current jams, in the format and settings it was saved with. No
   * question: the button names the file. `location` is the sheet's
   * Include location (D-109), as for every other export.
   */
  async saveOver(last: LastSave, location: boolean): Promise<void> {
    const doc = this.doc;
    if (!doc || !(await this.current())) return;
    await this.exporting({ format: last.format, project: last.project }, async (job, live) => {
      const saved = await api.saveOver(doc.id, this.saved(last.project), location, job);
      if (live()) this.exported(`Saved ${saved.join(', ')}`);
    });
  }

  /** Save As into a folder under the server's home folder, checked first as above. */
  async saveTo(opts: ExportOptions, folder: string, name: string, withRecipe: boolean): Promise<void> {
    const doc = this.doc;
    if (!doc || !(await this.current())) return;
    let checked: [ExportOptions, string[]] | null;
    try {
      checked = await this.askingIfTaken(opts, (o) => api.saveTo(doc.id, this.saved(o.project), o, folder, name, withRecipe, undefined, true));
    } catch (e) {
      this.fail(e);
      return;
    }
    if (!checked) return;
    await this.exporting(checked[0], async (job, live) => {
      const done = await this.askingIfTaken(checked[0], (o) => api.saveTo(doc.id, this.saved(o.project), o, folder, name, withRecipe, job));
      if (done && live()) this.exported(`Saved ${done[1].join(', ')}`);
    });
  }

  // -------------------------------------------------------------------------
  // Settings: the library and export folders (on the server, for every
  // device), loaded when the sheet opens.

  folderSettings = $state<FolderSettings | null>(null);

  async loadSettings(): Promise<void> {
    if (!this.config?.settings) return;
    try {
      this.folderSettings = await api.getSettings();
    } catch (e) {
      this.fail(e);
    }
  }

  /** Save the Settings window's changes, only what is in them. Throws, so
   *  the window can say why and stay open. A new library is what Open
   *  browses from now on; downloads is the desktop app's (D-102), null for
   *  the system's folder. */
  async saveSettings(s: { library?: string; export?: string; downloads?: string | null; save_format?: SaveFormat }): Promise<void> {
    if (s.library !== undefined || s.export !== undefined) {
      const cur = this.folderSettings ?? (await api.getSettings());
      this.folderSettings = await api.putSettings({
        ...cur,
        library: s.library ?? cur.library,
        export: s.export ?? cur.export,
      });
      if (s.library !== undefined) this.config = await api.getConfig();
    }
    if (s.downloads !== undefined) this.folderSettings = await api.setDownloads(s.downloads);
    if (s.save_format !== undefined) this.folderSettings = await api.putSaveFormat(s.save_format);
  }

  /** The desktop app only: the folders beyond home other devices may
   *  browse (D-101). */
  async setPlaces(folders: string[]): Promise<void> {
    try {
      this.folderSettings = await api.setPlaces(folders);
    } catch (e) {
      this.fail(e);
    }
  }

  async downloadRecipe(): Promise<void> {
    try {
      this.exportSnap = this.snapshot();
      const text = await api.recipeToToml(this.saved());
      await this.deliver(new Blob([text], { type: 'application/toml' }), `${this.stem()}.setlist.toml`);
    } catch (e) {
      this.fail(e);
    }
  }

  /**
   * The setlist as written out: with the photo's name, so opening that
   * photo again offers to continue from it (D-51); not for presets, which
   * belong to no photo. A project of a smush set not to keep its jams
   * leaves them out, with the pictures and sounds only they used (see
   * smush.ts): the open page keeps them all.
   */
  private saved(project = false): RecipeDto {
    const source = this.doc ? { source: this.doc.name } : {};
    if (!project || savesJams(this.recipe)) return { ...this.dto(true), ...source };
    const lean = withoutKeptJams($state.snapshot(this.recipe) as RecipeState, this.keptAssets().ids);
    return { ...this.dto(true, lean), ...source };
  }

  // -------------------------------------------------------------------------
  // Picking up old edits (SPEC 5e)

  /** Recipes made on the open photo, offered once it opens; [] once answered. */
  continueFrom = $state<SavedRecipe[]>([]);

  /** Load a recipe saved on the server (replacing the steps; undoable). */
  async loadSaved(r: SavedRecipe): Promise<void> {
    try {
      this.loadRecipe(await api.readRecipe(r), undefined, true);
      this.markSaved(this.snapshot());
      this.continueFrom = [];
      this.flash(`Loaded ${r.name}`);
    } catch (e) {
      this.fail(e);
    }
  }

  async importRecipe(file: File): Promise<void> {
    try {
      const dto = await api.recipeFromToml(await file.text());
      this.loadRecipe(dto, undefined, !!dto.source && dto.source === this.doc?.name);
      this.markSaved(this.snapshot());
      this.flash(`Loaded ${file.name}`);
    } catch (e) {
      this.fail(e);
    }
  }

  // -------------------------------------------------------------------------
  // Messages

  private fail(e: unknown): void {
    if (e instanceof ApiError && e.status === 404 && this.doc && /no longer open/.test(e.message)) {
      // The server restarted or closed the photo to make room.
      this.doc = null;
      this.setImage(null);
      this.view = FIT;
      this.dropCrops();
      this.setAside();
    }
    this.error = e instanceof Error ? e.message : String(e);
    // The server no longer holds the smushed picture (it was restarted):
    // with the jams kept, it is made again, to the same bytes.
    if (/smushed picture .* is missing/.test(this.error) && this.recipe.smush?.jams.length) void this.rebuildSmush();
  }

  /** Download a file, or offer it to the share sheet on a phone. */
  private async deliver(blob: Blob, name: string): Promise<void> {
    const file = new File([blob], name, { type: blob.type });
    if (api.shareFiles(file)) {
      this.hold(file);
    } else {
      const link = await api.linkFor(blob, name);
      // The desktop app saves it itself, and says where (D-102).
      if (this.desktop) {
        if (await delivery.save(link)) this.markSaved(this.exportSnap);
        return;
      }
      api.follow(link);
      this.markSaved(this.exportSnap);
      this.flash(`Downloaded ${name}`);
    }
  }

  /** Open the share sheet, or the viewer, for the waiting export (call from a tap). */
  async share(): Promise<void> {
    const file = this.ready;
    if (!file) return;
    if (!(file instanceof File)) {
      this.viewing = file;
      return;
    }
    try {
      await navigator.share({ files: [file] });
      this.taken();
      this.ready = null;
    } catch (e) {
      // Closing the sheet is not an error; keep the file for another try.
      if (!(e instanceof DOMException && e.name === 'AbortError')) this.fail(e);
    }
  }

  flash(msg: string): void {
    this.notice = msg;
    clearTimeout(this.noticeTimer);
    this.noticeTimer = setTimeout(() => (this.notice = null), 5000);
  }

  dismissError(): void {
    this.error = null;
  }
}

/** Resolve once the image is decoded, so swapping `src` never flashes blank. */
async function preload(url: string): Promise<void> {
  const img = new Image();
  img.src = url;
  try {
    await img.decode();
  } catch {
    // Show it anyway; the <img> will report its own failure.
  }
}

export const app = new App();
