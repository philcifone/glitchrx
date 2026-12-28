// RX-UI: export's kept choices, a near copy of photoRx's.
// Each format's encoder settings, remembered per browser (a convenience, like
// the brush size), and turned into what the server takes: only the settings
// that apply to the format. Which format is not kept here: it is the save
// format in Settings, the same on every device.

import type { ExportOptions, SaveFormat } from './types';

/** The formats, a project (.glrx, D-63) first, as lists show them. */
export const SAVE_FORMATS: { id: SaveFormat; label: string }[] = [
  { id: 'glrx', label: 'Project (.glrx)' },
  { id: 'tiff', label: 'TIFF' },
  { id: 'png', label: 'PNG' },
  { id: 'jpeg', label: 'JPEG' },
  { id: 'webp', label: 'WebP' },
  { id: 'avif', label: 'AVIF' },
  { id: 'dng', label: 'DNG' },
  { id: 'bmp', label: 'BMP' },
];

export interface ExportPrefs {
  jpegQuality: number;
  webpQuality: number;
  webpLossless: boolean;
  avifQuality: number;
  avifSpeed: number;
  /** Include location (D-109): the photo's GPS goes out with its camera
   *  info. Off until turned on, as phones do when sharing. */
  location: boolean;
}

/** The server's own defaults (core EncodeSettings). */
export const DEFAULT_PREFS: ExportPrefs = {
  jpegQuality: 95,
  webpQuality: 90,
  webpLossless: false,
  avifQuality: 80,
  avifSpeed: 6,
  location: false,
};

const whole = (v: unknown, lo: number, hi: number, fallback: number) =>
  typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v))) : fallback;

/** Settings from storage, with anything stale or broken replaced by defaults. */
export function cleanPrefs(saved: unknown): ExportPrefs {
  const s = (saved && typeof saved === 'object' ? saved : {}) as Partial<Record<keyof ExportPrefs, unknown>>;
  const d = DEFAULT_PREFS;
  return {
    jpegQuality: whole(s.jpegQuality, 1, 100, d.jpegQuality),
    webpQuality: whole(s.webpQuality, 1, 100, d.webpQuality),
    webpLossless: typeof s.webpLossless === 'boolean' ? s.webpLossless : d.webpLossless,
    avifQuality: whole(s.avifQuality, 1, 100, d.avifQuality),
    avifSpeed: whole(s.avifSpeed, 1, 10, d.avifSpeed),
    location: s.location === true,
  };
}

/** Whether the export can carry where the photo was taken, and so whether
 *  Include location applies (D-109): every kind but WebP and AVIF, which
 *  carry no metadata yet, and BMP, which has no place for it. As
 *  photoRx's (its D-87). */
export const carriesLocation = (f: SaveFormat) => f !== 'webp' && f !== 'avif' && f !== 'bmp';

/** What to send for an export as `f`. */
export function optionsOf(p: ExportPrefs, f: SaveFormat): ExportOptions {
  // Location only where it can go, and only when asked.
  const where = carriesLocation(f) && p.location ? { location: true } : {};
  // A project has no encoder settings; the format only keeps the request whole.
  if (f === 'glrx') return { format: 'tiff', project: true, ...where };
  switch (f) {
    case 'jpeg':
      return { format: 'jpeg', quality: p.jpegQuality, ...where };
    case 'webp':
      return p.webpLossless ? { format: 'webp', lossless: true } : { format: 'webp', quality: p.webpQuality };
    case 'avif':
      return { format: 'avif', quality: p.avifQuality, speed: p.avifSpeed };
    default:
      return { format: f, ...where };
  }
}

/** Whether the export throws detail away (and so smooths fine glitch texture). */
export const isLossy = (p: ExportPrefs, f: SaveFormat) => f === 'jpeg' || f === 'avif' || (f === 'webp' && !p.webpLossless);

/** The WebP format's limit on each side. */
export const WEBP_MAX_SIDE = 16383;
