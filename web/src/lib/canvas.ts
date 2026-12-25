// The canvas size, worked out as the server does (fit_size in the core, and
// rx-ui's cropRect): integer arithmetic after one rounding, so the GUI and
// the server agree to the pixel on how large the canvas is.

import { cropRect } from 'rx-ui/crop';
import type { RecipeDto } from './types';
import { turnedSize } from './turn';

/** Fit `w` x `h` inside `maxW` x `maxH`, keeping the aspect and never enlarging. */
export function fitSize(w: number, h: number, maxW: number, maxH: number): [number, number] {
  w = Math.max(1, w);
  h = Math.max(1, h);
  if (w <= maxW && h <= maxH) return [w, h];
  if (w * maxH >= h * maxW) return [Math.max(1, maxW), Math.max(1, Math.floor((h * maxW) / w))];
  return [Math.max(1, Math.floor((w * maxH) / h)), Math.max(1, maxH)];
}

/** The work sizes offered under the photo (the longest side; null is full size). */
export const WORK_SIZES: { size: number | null; label: string }[] = [
  { size: null, label: 'Full' },
  { size: 4096, label: '4K' },
  { size: 2048, label: '2K' },
  { size: 1024, label: '1K' },
];

/** What a recipe says about its canvas: also true of the GUI's own state. */
type Framing = Pick<RecipeDto, 'crop' | 'crop_result' | 'work_size' | 'frame'>;

/**
 * The picture a recipe makes of a photo (its size as opened), at full
 * resolution: turned, cropped, then shrunk to the work size; or with a crop
 * of the result, the frame cut last.
 */
export function canvasOf(r: Framing, photo: { w: number; h: number }): { w: number; h: number } {
  const p = turnedSize(photo.w, photo.h, r.frame?.turns ?? 0);
  const c = cropRect(r.crop_result ? undefined : r.crop, p.w, p.h);
  const [w, h] = r.work_size ? fitSize(c.w, c.h, r.work_size, r.work_size) : [c.w, c.h];
  if (!r.crop || !r.crop_result) return { w, h };
  const f = cropRect(r.crop, w, h);
  return { w: f.w, h: f.h };
}

/** Whether two canvases have the same shape and size (unknown ones do not). */
export function sameCanvas(a: { w: number; h: number } | null | undefined, b: { w: number; h: number } | null | undefined): boolean {
  return !!a && !!b && a.w === b.w && a.h === b.h;
}
