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

/** Settings that change nothing (a raw as shot), which a setlist leaves out. */
export function isAsShot(d: Develop | undefined): boolean {
  return (
    !d ||
    (d.temperature === undefined &&
      d.tint === undefined &&
      !d.exposure &&
      !d.highlights &&
      !d.shadows &&
      (d.version ?? 1) === 1)
  );
}

const signed = (v: number, digits: number) => `${v > 0 ? '+' : v < 0 ? '-' : ''}${Math.abs(v).toFixed(digits)}`;

/**
 * The settings in a few words, as the CLI's `--info` says them
 * (`raw::describe`): "4800 K, tint +6, +0.7 EV, highlights 60".
 */
export function describeDevelop(d: Develop): string {
  const parts: string[] = [];
  if (d.temperature !== undefined) parts.push(`${d.temperature.toFixed(0)} K`);
  if (d.tint !== undefined) parts.push(`tint ${signed(d.tint, 0)}`);
  if (d.exposure) parts.push(`${signed(d.exposure, 1)} EV`);
  if (d.highlights) parts.push(`highlights ${d.highlights.toFixed(0)}`);
  if (d.shadows) parts.push(`shadows ${d.shadows.toFixed(0)}`);
  return parts.length ? parts.join(', ') : 'as shot';
}

/** Settings read from storage or a file, or undefined when they are not settings at all. */
export function cleanDevelop(v: unknown): Develop | undefined {
  if (!v || typeof v !== 'object') return undefined;
  const o = v as Record<string, unknown>;
  const num = (k: string) => (typeof o[k] === 'number' && Number.isFinite(o[k]) ? (o[k] as number) : undefined);
  const d: Develop = {};
  for (const k of ['version', 'temperature', 'tint', 'exposure', 'highlights', 'shadows'] as const) {
    const n = num(k);
    if (n !== undefined) d[k] = n;
  }
  return isAsShot(d) ? undefined : d;
}
