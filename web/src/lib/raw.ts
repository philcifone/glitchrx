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
  'color_noise',
  'dehaze',
  'vibrance',
  'saturation',
  'sharpen',
] as const;

/**
 * Settings that change nothing (a raw as shot), which a setlist leaves out.
 * The version alone changes nothing: version 2's as shot looks as version
 * 1's did.
 */
export function isAsShot(d: Develop | undefined): boolean {
  return (
    !d ||
    (d.temperature === undefined &&
      d.tint === undefined &&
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
  plain(d.noise, 'noise');
  plain(d.color_noise, 'color noise');
  plain(d.sharpen, 'sharpen');
  plus(d.dehaze, 'dehaze');
  plus(d.vibrance, 'vibrance');
  plus(d.saturation, 'saturation');
  return parts.length ? parts.join(', ') : 'as shot';
}

/**
 * Settings read from storage or a file, as version 2, or undefined when
 * they are not settings at all or are as shot. In a version 1 table, or
 * one without a version (which rx-raw reads as version 1), Highlights
 * changes sign, the picture the same (rx-raw's `upgraded`).
 */
export function cleanDevelop(v: unknown): Develop | undefined {
  if (!v || typeof v !== 'object') return undefined;
  const o = v as Record<string, unknown>;
  const num = (k: string) => (typeof o[k] === 'number' && Number.isFinite(o[k]) ? (o[k] as number) : undefined);
  const d: Develop = {};
  const version = num('version');
  if (version !== undefined) d.version = version;
  for (const k of NUMBERS) {
    const n = num(k);
    if (n !== undefined) d[k] = n;
  }
  if (typeof o.curve === 'string' && o.curve) d.curve = o.curve;
  if (o.rebuild_highlights === true) d.rebuild_highlights = true;
  // No version means version 1, as in rx-raw; the result is always
  // version 2, so the server reads it as it is meant.
  if ((d.version ?? 1) === 1 && d.highlights) d.highlights = -d.highlights;
  d.version = 2;
  return isAsShot(d) ? undefined : d;
}
