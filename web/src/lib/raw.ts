// Raw photos (0.7.0, D-98): RAF, CR2 and DNG, developed on the server by
// photoRx's rx-raw. The GUI has no controls for how a raw is developed; it
// keeps the settings a loaded setlist or project brought (its `[develop]`
// table) and names them in the status bar.

import type { Develop } from './types';

/** The raw kinds, as the server names a photo's format. */
export const RAW_FORMATS = ['raf', 'cr2', 'dng'] as const;

/** Whether a photo's format (`DocInfo.format`) is a raw. */
export const isRawFormat = (format: string | undefined): boolean =>
  !!format && (RAW_FORMATS as readonly string[]).includes(format);

/** A raw's kind from its file name (`RAF`, `CR2`, `DNG`), for the file browser's tag; null otherwise. */
export function rawKind(name: string): string | null {
  const ext = name.toLowerCase().match(/\.([a-z0-9]+)$/)?.[1];
  return ext && isRawFormat(ext) ? ext.toUpperCase() : null;
}

/** The number keys of a `[develop]` table, besides `version`. */
const NUMBERS = [
  'temperature',
  'tint',
  'exposure',
  'highlights',
  'shadows',
  'whites',
  'blacks',
  'noise',
  'dehaze',
  'vibrance',
  'saturation',
  'sharpen',
] as const;

/** The look of a setlist or project that does not say (the server's
 *  `raw::UNRECORDED`): every one from before versions were recorded. */
export const UNRECORDED = 2;

/**
 * Whether the settings are the raw as shot. The version may still differ, and
 * so may the look; color noise set to 0 is a setting, as left out it is the
 * version's own.
 */
export function isAsShot(d: Develop | undefined): boolean {
  return (
    !d ||
    (d.temperature === undefined &&
      d.tint === undefined &&
      d.color_noise === undefined &&
      NUMBERS.every((k) => !d[k]) &&
      !d.curve &&
      !d.rebuild_highlights)
  );
}

const signed = (v: number, digits: number) => `${v > 0 ? '+' : v < 0 ? '-' : ''}${Math.abs(v).toFixed(digits)}`;

/**
 * The settings in a few words, as the CLI's `--info` says them
 * (`raw::describe`, kept in step): "4800 K, tint +6, +0.7 EV, highlights -60".
 */
export function describeDevelop(d: Develop): string {
  const parts: string[] = [];
  if (d.temperature !== undefined) parts.push(`${d.temperature.toFixed(0)} K`);
  if (d.tint !== undefined) parts.push(`tint ${signed(d.tint, 0)}`);
  if (d.exposure) parts.push(`${signed(d.exposure, 1)} EV`);
  // Version 1's Highlights ran the other way (rx-raw's `upgraded`); a
  // table without a version is version 1, as in rx-raw.
  const highlights = (d.version ?? 1) === 1 ? -(d.highlights ?? 0) : d.highlights;
  const plain = (v: number | undefined, name: string) => v && parts.push(`${name} ${v.toFixed(0)}`);
  const plus = (v: number | undefined, name: string) => v && parts.push(`${name} ${signed(v, 0)}`);
  plus(highlights, 'highlights');
  plus(d.shadows, 'shadows');
  plus(d.whites, 'white point');
  plus(d.blacks, 'black point');
  if (d.curve) parts.push('curve');
  if (d.rebuild_highlights) parts.push('rebuilt highlights');
  // Said whenever it is set, a 0 too: left out, it is the version's own.
  if (d.color_noise !== undefined) parts.push(`color noise ${d.color_noise.toFixed(0)}`);
  plain(d.noise, 'noise');
  plain(d.sharpen, 'sharpen');
  plus(d.dehaze, 'dehaze');
  plus(d.vibrance, 'vibrance');
  plus(d.saturation, 'saturation');
  return parts.length ? parts.join(', ') : 'as shot';
}

/**
 * Settings read from storage or a file, or undefined when they are not
 * settings at all or say nothing. A version 1 table, or one without a version
 * (which rx-raw reads as version 1), becomes version 2: Highlights changes
 * sign, the picture the same (rx-raw's `upgraded`). A later version looks
 * different, so it stays, alone too.
 */
export function cleanDevelop(v: unknown): Develop | undefined {
  if (!v || typeof v !== 'object') return undefined;
  const o = v as Record<string, unknown>;
  const num = (k: string) => (typeof o[k] === 'number' && Number.isFinite(o[k]) ? (o[k] as number) : undefined);
  const d: Develop = {};
  const version = num('version');
  if (version !== undefined) d.version = version;
  for (const k of [...NUMBERS, 'color_noise'] as const) {
    const n = num(k);
    if (n !== undefined) d[k] = n;
  }
  if (typeof o.curve === 'string' && o.curve) d.curve = o.curve;
  if (o.rebuild_highlights === true) d.rebuild_highlights = true;
  // No version means version 1, as in rx-raw.
  if ((d.version ?? 1) === 1) {
    if (isAsShot(d)) return undefined;
    if (d.highlights) d.highlights = -d.highlights;
    d.version = 2;
  }
  return d;
}

/**
 * The raw settings a loaded setlist leaves on the open photo. A setlist from
 * elsewhere changes the look only by real settings: its version alone says how
 * the raw it was made on was developed. This photo's `own` edit brings its look
 * back, and one that does not say was made with the first.
 */
export function loadedDevelop(d: Develop | undefined, own: boolean, developing: number | undefined): Develop | undefined {
  const kept = own ? (d ?? { version: UNRECORDED }) : d;
  if (!isAsShot(kept)) return kept;
  return own && developing !== undefined && kept?.version !== developing ? kept : undefined;
}
