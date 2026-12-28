// Thin fetch wrappers around the glitchrx serve API. Same origin only, so the
// access-token cookie (if any) rides along automatically.

import * as desktop from './desktop';
import type { Frame,
  DocInfo,
  EffectInfo,
  ExportFormat,
  ExportOptions,
  FolderListing,
  FolderSettings,
  SaveFormat,
  Listing,
  PictureInfo,
  SoundInfo,
  PresetInfo,
  RecipeDto,
  SavedRecipe,
  ServerConfig,
  LastSave,
} from './types';

import type { Drawn, Font, Text } from 'rx-ui/letters';
import type { Machine } from './machine';
import { parseJams, type JamTimes } from './readout';

/** An error from the server, with its HTTP status. */
export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** A preview that ran over the server's time budget (SPEC 9.2). */
export class TooHeavyError extends ApiError {
  constructor(
    status: number,
    message: string,
    /** When it stopped, in ms, and what the jams had taken by then. */
    public ms = 0,
    public jams: JamTimes | null = null,
    public id: number | null = null,
  ) {
    super(status, message);
  }
}

/**
 * A save found its name taken (D-93): ask Replace, Keep both or Cancel,
 * then save again with the answer. `replaceable` is false where Replace
 * is never allowed (the open photo's own file, a folder of that name).
 */
export class TakenError extends ApiError {
  constructor(
    message: string,
    public file: string,
    public replaceable: boolean,
  ) {
    super(409, message);
  }
}

/** Throw a TakenError for a save's "already exists" answer. */
async function failTaken(res: Response): Promise<void> {
  if (res.status !== 409 || !res.headers.get('x-taken')) return;
  let body: { error?: string; file?: string; replaceable?: boolean } = {};
  try {
    body = await res.json();
  } catch {
    // Keep the defaults below.
  }
  throw new TakenError(body.error ?? 'already exists', body.file ?? '', !!body.replaceable);
}

async function fail(res: Response): Promise<never> {
  let msg = `${res.status} ${res.statusText}`;
  try {
    const body = await res.json();
    if (body && typeof body.error === 'string') msg = body.error;
  } catch {
    // Not JSON (for example the token page); keep the status line.
  }
  throw new ApiError(res.status, msg);
}

async function json<T>(res: Response): Promise<T> {
  if (!res.ok) await fail(res);
  return (await res.json()) as T;
}

function postJson(url: string, body: unknown, signal?: AbortSignal): Promise<Response> {
  return fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    signal,
  });
}

export const getConfig = async () => json<ServerConfig>(await fetch('/api/config'));
export const getEffects = async () => json<EffectInfo[]>(await fetch('/api/effects'));

/** The fonts, each with its name drawn in it. */
export const getFonts = async () => json<Font[]>(await fetch('/api/fonts'));
/** Texts as outlines, for the page to draw. */
export const drawLetters = async (texts: Text[]) => json<Drawn[]>(await postJson('/api/letters', texts));

export async function uploadPhoto(file: File): Promise<DocInfo> {
  const res = await fetch(`/api/docs?name=${encodeURIComponent(file.name)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/octet-stream' },
    body: file,
  });
  return json<DocInfo>(res);
}

/** Info about a photo that is still open on the server (404 if not). */
export async function getDoc(id: string): Promise<DocInfo> {
  return json<DocInfo>(await fetch(`/api/docs/${encodeURIComponent(id)}`));
}

export async function openServerPhoto(path: string): Promise<DocInfo> {
  return json<DocInfo>(await postJson('/api/docs/open', { path }));
}

export async function browse(path: string): Promise<Listing> {
  return json<Listing>(await fetch(`/api/browse?path=${encodeURIComponent(path)}`));
}

/** A file's thumbnail. With its modification time (`v`, from the listing)
 *  the address changes with the file, so the browser keeps it until then. */
export const thumbUrl = (path: string, v?: number) =>
  `/api/thumb?path=${encodeURIComponent(path)}${v ? `&v=${v}` : ''}`;

/** Add a picture from this device to the setlists' pictures (0.10.0). */
export async function uploadPicture(file: File): Promise<PictureInfo> {
  const res = await fetch(`/api/pictures?name=${encodeURIComponent(file.name)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/octet-stream' },
    body: file,
  });
  return json<PictureInfo>(res);
}

/** Add a picture from the server's library. */
export async function openServerPicture(path: string): Promise<PictureInfo> {
  return json<PictureInfo>(await postJson('/api/pictures/open', { path }));
}

/** What the server holds of a picture; null when it is missing. */
export async function getPicture(id: string): Promise<PictureInfo | null> {
  const res = await fetch(`/api/pictures/${encodeURIComponent(id)}`);
  if (res.status === 404) return null;
  return json<PictureInfo>(res);
}

export const pictureThumbUrl = (id: string) => `/api/pictures/${encodeURIComponent(id)}/thumb`;

/**
 * Add a sound from this device to the setlists' sounds (0.10.0). The
 * server decodes it (MP3, M4A, FLAC, WAV, Ogg) and keeps its samples.
 */
export async function uploadSound(file: File): Promise<SoundInfo> {
  const res = await fetch(`/api/sounds?name=${encodeURIComponent(file.name)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/octet-stream' },
    body: file,
  });
  return json<SoundInfo>(res);
}

/** What the server holds of a sound; null when it is missing. */
export async function getSound(id: string): Promise<SoundInfo | null> {
  const res = await fetch(`/api/sounds/${encodeURIComponent(id)}`);
  if (res.status === 404) return null;
  return json<SoundInfo>(res);
}

export interface PreviewResult {
  blob: Blob;
  width: number;
  height: number;
  ms: number;
  /** What each jam took; null from a server that does not say. */
  jams: JamTimes | null;
  /** The render's number, for asking what its jams read and wrote. */
  id: number | null;
  /** For a crop: the full-resolution pixels it shows (x, y, w, h). */
  crop: { x: number; y: number; w: number; h: number } | null;
  /** Pictures the jams use that the server does not hold (passed through). */
  missing: string[];
  /** Sounds the same way. */
  missingSounds: string[];
}

/**
 * Render a preview covering a `maxW` x `maxH` box (device pixels). With
 * `exact`, the server bends the full-resolution photo and then shrinks it,
 * which is exactly the export but slower. Resolves to null when the server
 * dropped it for a newer request; throws TooHeavyError over the budget.
 * With `crop` (fractions of the photo), only that part, cut from the
 * full-resolution render (or the original): the zoomed view's patch.
 */
function parseCrop(v: string | null): PreviewResult['crop'] {
  const n = (v ?? '').split(',').map(Number);
  return n.length === 4 && n.every(Number.isFinite) ? { x: n[0], y: n[1], w: n[2], h: n[3] } : null;
}

const renderId = (h: Headers): number | null => Number(h.get('x-render-id')) || null;

/** What the server is doing, for the opened bottom bar. */
export async function machine(docId?: string, render?: number | null): Promise<Machine> {
  const q = new URLSearchParams();
  if (docId) q.set('doc', docId);
  if (render) q.set('render', String(render));
  const res = await fetch(`/api/machine?${q}`, { cache: 'no-store' });
  if (!res.ok) await fail(res);
  return res.json();
}

export async function preview(
  docId: string,
  recipe: RecipeDto,
  maxW: number,
  maxH: number,
  exact = false,
  crop?: { x: number; y: number; w: number; h: number },
  original = false,
  /** A background tile of the zoom prefetch (0.11.1, as photoRx 0.17.0's),
   *  cancelled by this signal. */
  signal?: AbortSignal,
  /** For the lens: it competes with other lens requests alone, not with the
   *  zoomed view's. */
  lens = false,
): Promise<PreviewResult | null> {
  // The original comes with the recipe too: its work size frames it.
  const body = {
    recipe,
    ...(original ? { original: true } : { exact }),
    max_w: maxW,
    max_h: maxH,
    ...(crop ? { crop } : {}),
    ...(lens ? { lens } : {}),
  };
  const res = await postJson(`/api/docs/${docId}/preview`, body, signal);
  if (res.status === 204) return null;
  if (res.headers.get('x-too-heavy')) {
    let msg = 'too heavy to preview live';
    try {
      msg = (await res.json()).error ?? msg;
    } catch {
      // keep the default message
    }
    throw new TooHeavyError(res.status, msg, Number(res.headers.get('x-render-ms') ?? 0), parseJams(res.headers.get('x-jams')), renderId(res.headers));
  }
  if (!res.ok) await fail(res);
  const h = res.headers;
  return {
    blob: await res.blob(),
    width: Number(h.get('x-width') ?? 0),
    height: Number(h.get('x-height') ?? 0),
    ms: Number(h.get('x-render-ms') ?? 0),
    jams: parseJams(h.get('x-jams')),
    id: renderId(h),
    crop: parseCrop(h.get('x-crop')),
    missing: (h.get('x-missing-pictures') ?? '').split(' ').filter(Boolean),
    missingSounds: (h.get('x-missing-sounds') ?? '').split(' ').filter(Boolean),
  };
}

/** The part of the picture (or the original) the lens looks at. */
export const lensPreview = (docId: string, recipe: RecipeDto, maxW: number, maxH: number, part: { x: number; y: number; w: number; h: number }, original: boolean) =>
  preview(docId, recipe, maxW, maxH, true, part, original, undefined, true);

/** The picture as it reaches jam `step` (from 0; with no jams, the photo), for
 *  the mask parts that read one: the whole canvas, whatever crops the result. */
export async function pictureBefore(docId: string, recipe: RecipeDto, step: number, maxW: number, maxH: number): Promise<Blob> {
  const res = await postJson(`/api/docs/${docId}/before`, { recipe, step, max_w: maxW, max_h: maxH });
  if (!res.ok) await fail(res);
  return res.blob();
}

/**
 * A step's mask at preview size, as a PNG of `tint` with the mask as alpha,
 * for laying over the preview. `step` counts the steps sent, from 0.
 */
export async function maskView(
  docId: string,
  recipe: RecipeDto,
  step: number,
  maxW: number,
  maxH: number,
  tint: [number, number, number],
  /** A group's mask instead (0.10.0): its number in the setlist, from 1. */
  group?: number,
): Promise<Blob> {
  const res = await postJson(`/api/docs/${docId}/mask`, {
    recipe,
    step,
    ...(group ? { group } : {}),
    max_w: maxW,
    max_h: maxH,
    tint,
  });
  if (!res.ok) await fail(res);
  return res.blob();
}

/**
 * One of a collage jam's pieces (its number in the setlist), cut out of the
 * picture as it reaches the jam, and where it lies: x, y, width and height, as
 * shares of the photo. Null while its outline covers nothing. `step` counts
 * the steps sent, from 0; `long`, how large to have it: no larger than on a
 * photo with that long an edge.
 */
export async function cutout(
  docId: string,
  recipe: RecipeDto,
  step: number,
  piece: number,
  maxW: number,
  maxH: number,
  long: number,
): Promise<{ blob: Blob; place: [number, number, number, number] } | null> {
  const res = await postJson(`/api/docs/${docId}/cutout`, { recipe, step, piece, max_w: maxW, max_h: maxH, long });
  if (!res.ok) await fail(res);
  if (res.status === 204) return null;
  const place = (res.headers.get('x-place') ?? '').split(',').map(Number) as [number, number, number, number];
  return { blob: await res.blob(), place };
}

/** Counts per level (256 each) of the picture as it reaches a step. */
export interface Histogram {
  red: number[];
  green: number[];
  blue: number[];
  luma: number[];
}

export async function histogram(docId: string, recipe: RecipeDto, step: number, maxW: number, maxH: number): Promise<Histogram> {
  return json<Histogram>(await postJson(`/api/docs/${docId}/histogram`, { recipe, step, max_w: maxW, max_h: maxH }));
}

/**
 * Guided upright: the frame that makes `lines` vertical or horizontal, drawn
 * on a `w` x `h` photo as `frame` has it, in its pixels.
 */
export async function upright(frame: Frame, w: number, h: number, lines: number[][]): Promise<Frame> {
  return json<Frame>(await postJson('/api/tilt/upright', { frame, width: w, height: h, lines }));
}

/**
 * Smush (0.10.0): the server renders the setlist through its first
 * `through` jams at full size and holds the picture.
 */
export async function smush(docId: string, recipe: RecipeDto, through: number): Promise<{ picture: string; bytes: number }> {
  return json(await postJson(`/api/docs/${docId}/smush`, { recipe, through }));
}

const presetUrl = (name: string) => `/api/presets/${encodeURIComponent(name)}`;

export const listPresets = async () => json<PresetInfo[]>(await fetch('/api/presets'));

export const getPreset = async (name: string) => json<RecipeDto>(await fetch(presetUrl(name)));

/** Save a preset. Throws ApiError 409 when the name is taken and not `replace`. */
export async function savePreset(name: string, recipe: RecipeDto, replace: boolean): Promise<string> {
  const res = await fetch(presetUrl(name), {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ recipe, replace }),
  });
  return (await json<{ name: string }>(res)).name;
}

export async function deletePreset(name: string): Promise<void> {
  const res = await fetch(presetUrl(name), { method: 'DELETE' });
  if (!res.ok) await fail(res);
}

/**
 * A finished file waiting on the server for a few minutes. Downloads go
 * through these rather than `blob:` URLs: Firefox on iOS names a blob
 * download after its random id and ignores the name asked for.
 */
export interface DownloadLink {
  url: string;
  name: string;
}

/** Full-resolution export, held behind a download link. */
export async function exportLink(docId: string, recipe: RecipeDto, opts: ExportOptions, job?: string): Promise<DownloadLink> {
  return json<DownloadLink>(await postJson(`/api/docs/${docId}/export`, { recipe, ...opts, link: true, job }));
}

/** How far export `id` has got (D-85); null when it is not (or no longer) under way. */
export async function exportProgress(id: string): Promise<{ stage: 'render' | 'encode'; done: number; total: number } | null> {
  const res = await fetch(`/api/exports/${encodeURIComponent(id)}`);
  if (res.status === 404) return null;
  return json(res);
}

/** Stop export `id` (D-85); nothing it would have written is written. */
export async function cancelExport(id: string): Promise<void> {
  const res = await fetch(`/api/exports/${encodeURIComponent(id)}/cancel`, { method: 'POST' });
  if (!res.ok) await fail(res);
}

/** A small file made here (a recipe), held behind a download link. */
export async function linkFor(blob: Blob, name: string): Promise<DownloadLink> {
  const res = await fetch(`/api/downloads?name=${encodeURIComponent(name)}`, {
    method: 'POST',
    headers: { 'Content-Type': blob.type || 'application/octet-stream' },
    body: blob,
  });
  return json<DownloadLink>(res);
}

/** The file behind a link, for the share sheet. */
export async function fetchLink(link: DownloadLink): Promise<File> {
  const res = await fetch(link.url);
  if (!res.ok) await fail(res);
  const blob = await res.blob();
  return new File([blob], link.name, { type: blob.type });
}

/** What an export is, as a MIME type (to ask the share sheet before fetching). */
export function mimeOf(opts: ExportOptions): string {
  if (opts.project) return 'application/vnd.glitchrx.project';
  return `image/${opts.format}`;
}

/**
 * Save next to the original on the server; returns the paths written. A
 * taken name throws TakenError. With `check`, only the name is checked:
 * nothing is rendered or written, and the answer is empty.
 */
export async function saveOnServer(
  docId: string,
  recipe: RecipeDto,
  opts: ExportOptions,
  withRecipe: boolean,
  job?: string,
  check = false,
): Promise<string[]> {
  const res = await postJson(`/api/docs/${docId}/save`, {
    recipe,
    ...opts,
    with_recipe: withRecipe,
    job,
    check,
  });
  await failTaken(res);
  if (check && res.ok) return [];
  return (await json<{ saved: string[] }>(res)).saved;
}

/**
 * Save As into a folder under the server's home folder; returns the paths
 * written. A taken name throws TakenError (D-93). With `check`, only the
 * name is checked, as for saveOnServer.
 */
export async function saveTo(
  docId: string,
  recipe: RecipeDto,
  opts: ExportOptions,
  folder: string,
  name: string,
  withRecipe: boolean,
  job?: string,
  check = false,
): Promise<string[]> {
  const res = await postJson(`/api/docs/${docId}/save-to`, { recipe, ...opts, folder, name, with_recipe: withRecipe, job, check });
  await failTaken(res);
  if (check && res.ok) return [];
  return (await json<{ saved: string[] }>(res)).saved;
}

/**
 * The name to suggest (no extension, D-93): the one this photo was last
 * exported under, or with none yet its -glitch name; never the open
 * photo's own file in that folder (or next to it, with no folder).
 */
export async function suggestName(docId: string, folder: string | null, format: ExportFormat, project = false): Promise<string> {
  const res = await postJson(`/api/docs/${docId}/suggest`, { ...(folder === null ? {} : { folder }), format, project });
  return (await json<{ name: string }>(res)).name;
}

/** Where this photo was last saved on the server (D-96), or null. */
export const lastSave = async (docId: string) => json<LastSave | null>(await fetch(`/api/docs/${docId}/last-save`));

/**
 * Save over the file this photo was last saved to (D-96), in the format
 * and settings it was saved with; returns the paths written. `location`
 * is the sheet's Include location as it is now, as for every export (D-109).
 */
export async function saveOver(docId: string, recipe: RecipeDto, location: boolean, job?: string): Promise<string[]> {
  const res = await postJson(`/api/docs/${docId}/save-over`, { recipe, job, location });
  return (await json<{ saved: string[] }>(res)).saved;
}

export const getSettings = async () => json<FolderSettings>(await fetch('/api/settings'));

/** What Export saves as, on every device. */
export async function putSaveFormat(save_format: SaveFormat): Promise<FolderSettings> {
  const res = await fetch('/api/settings/save-format', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ save_format }),
  });
  return json<FolderSettings>(res);
}

export async function putSettings(s: FolderSettings): Promise<FolderSettings> {
  const res = await fetch('/api/settings', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ library: s.library, export: s.export }),
  });
  return json<FolderSettings>(res);
}

/** Desktop app only: set the folders beyond home other devices may
 *  browse, in full (D-101). */
export async function setPlaces(folders: string[]): Promise<FolderSettings> {
  const res = await fetch('/api/places', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ folders }),
  });
  return json<FolderSettings>(res);
}

/** Desktop app only: the system's folder dialog, opening at `start` (a
 *  folder as the picker has it: relative to `home`, or in full). The folder
 *  chosen, as the picker has folders, or null if cancelled. */
export async function desktopFolder(title: string, start: string | null, home: string | null): Promise<string | null> {
  const full = start === null ? home : start.startsWith('/') ? start : home ? `${home}/${start}` : null;
  const chosen = await desktop.pickFolder(title, full);
  if (chosen === null) return null;
  const res = await postJson('/api/desktop/folder', { path: chosen });
  return (await json<{ path: string }>(res)).path;
}

/** Desktop app only: choose the Downloads folder; null for the system's. */
export async function setDownloads(folder: string | null): Promise<FolderSettings> {
  const res = await fetch('/api/desktop/downloads', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ folder }),
  });
  return json<FolderSettings>(res);
}

/** Open to other devices, on or off (D-106). The server starts again on
 *  the network, or on this computer only, when it changes (`restarting`). */
export const setOtherDevices = async (open: boolean) =>
  json<{ restarting: boolean }>(await postJson('/api/desktop/other-devices', { open }));

/** A new token: other devices sign in again. The server starts again. */
export const newToken = async () => json<{ token: string }>(await postJson('/api/desktop/token', {}));

/** The QR code that signs a phone in at `address`, as an object URL for an
 *  image (fetched, as the request needs the window's key). */
export async function addressQr(address: string): Promise<string> {
  const res = await fetch(`/api/desktop/qr?address=${encodeURIComponent(address)}`);
  if (!res.ok) await fail(res);
  return URL.createObjectURL(await res.blob());
}

/** After a restart: wait until the server answers again (or give up). */
export async function waitForServer(giveUpMs = 30_000): Promise<boolean> {
  const until = Date.now() + giveUpMs;
  await new Promise((ok) => setTimeout(ok, 600)); // let it stop first
  while (Date.now() < until) {
    try {
      // Unauthenticated, so any answer means it is back.
      const res = await fetch('/favicon.svg', { cache: 'no-store' });
      if (res.ok) return true;
    } catch {
      // Not answering yet: it is starting.
    }
    await new Promise((ok) => setTimeout(ok, 400));
  }
  return false;
}

/** A file the desktop app saved: its full path, folder (as a person reads
 *  it) and name. */
export interface SavedFile {
  path: string;
  dir: string;
  name: string;
}

/** Desktop app only: save the file behind a download link into the
 *  Downloads folder, under a free name (D-102). */
export const saveDownload = async (link: DownloadLink) =>
  json<SavedFile>(await postJson('/api/desktop/save-download', { url: link.url }));

/** Desktop app only: open the file manager on a file just saved. */
export async function reveal(path: string): Promise<void> {
  const res = await postJson('/api/desktop/reveal', { path });
  if (!res.ok) await fail(res);
}

export const folders = async (path: string) =>
  json<FolderListing>(await fetch(`/api/folders?path=${encodeURIComponent(path)}`));

/** Make a folder inside `path` (relative to home); returns its listing. A taken name is a 409. */
export const newFolder = async (path: string, name: string) =>
  json<FolderListing>(await postJson('/api/folders', { path, name }));

/** Desktop app: what Save as wrote, or skipped (an existing recipe file). */
export interface SavedAs {
  saved: string[];
  skipped: string[];
}

/** Desktop app: open the file at `path` (in full), chosen in the app. */
const openPath = async (path: string) => json<DocInfo>(await postJson('/api/desktop/open', { path }));

/** Desktop app: the system's Open dialog (starting in `start`, in full),
 *  then open the file. `null` if the user cancelled. */
export async function desktopOpen(start: string | null): Promise<DocInfo | null> {
  const path = await desktop.pickPhoto(start);
  return path === null ? null : openPath(path);
}

/** Desktop app: the file it was started with (a double-clicked project), once; else null. */
export async function desktopLaunch(): Promise<DocInfo | null> {
  const path = await desktop.launchFile();
  return path === null ? null : openPath(path);
}

/** Desktop app: the system's Save dialog, starting where the server
 *  suggests, then render and write there. `null` if the user cancelled. */
export async function saveAs(
  docId: string,
  recipe: RecipeDto,
  opts: ExportOptions,
  withRecipe: boolean,
  job?: string,
): Promise<SavedAs | null> {
  const where = await json<{ dir: string | null; name: string }>(
    await postJson(`/api/docs/${docId}/save-as/where`, { format: opts.format, project: !!opts.project }),
  );
  const path = await desktop.pickSaveTarget(where.dir, where.name);
  if (path === null) return null;
  const res = await postJson(`/api/docs/${docId}/save-as`, { recipe, ...opts, with_recipe: withRecipe, job, path });
  return json<SavedAs>(res);
}

export async function recipeToToml(recipe: RecipeDto): Promise<string> {
  const res = await postJson('/api/recipe/to-toml', recipe);
  if (!res.ok) await fail(res);
  return res.text();
}

/** Recipes saved in the library and export folders, newest first. */
export async function listRecipes(): Promise<SavedRecipe[]> {
  return json<SavedRecipe[]>(await fetch('/api/recipes'));
}

/** Read one of them. */
export async function readRecipe(r: SavedRecipe): Promise<RecipeDto> {
  const q = new URLSearchParams({ place: r.place, path: r.path });
  return json<RecipeDto>(await fetch(`/api/recipe?${q}`));
}

export async function recipeFromToml(text: string): Promise<RecipeDto> {
  return json<RecipeDto>(await fetch('/api/recipe/from-toml', { method: 'POST', body: text }));
}

/** The file name from a Content-Disposition header (RFC 6266). */
function filenameOf(res: Response): string | null {
  const cd = res.headers.get('content-disposition') ?? '';
  const star = /filename\*=UTF-8''([^;]+)/i.exec(cd);
  if (star) return decodeURIComponent(star[1]);
  const plain = /filename="([^"]+)"/i.exec(cd);
  return plain ? plain[1] : null;
}

/**
 * Whether to hand files to the share sheet instead of downloading them:
 * touch devices that can share files (iOS, Android). On iOS this is the
 * native way to save (Save Image, Save to Files, AirDrop), and in an app
 * added to the home screen a download could open the file in place, with
 * no back button to return.
 */
export function shareFiles(file: File): boolean {
  return (
    touch() &&
    typeof navigator.canShare === 'function' &&
    navigator.canShare({ files: [file] })
  );
}

/** A phone or tablet: touch is the main way in (`pointer: coarse`). */
export function touch(): boolean {
  return matchMedia('(pointer: coarse)').matches;
}

/** Start downloading a link: a plain GET the browser saves under the server's name. */
export function follow(link: DownloadLink): void {
  const a = document.createElement('a');
  a.href = link.url;
  a.download = link.name;
  document.body.appendChild(a);
  a.click();
  a.remove();
}
