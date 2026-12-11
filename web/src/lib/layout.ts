// Pixel layout (0.10.0): the order the jams read the photo's bytes in,
// as the core's `layout` module describes. Written as `normal`, `planar`,
// or `bmp` with `+8bit` (a 256-color palette) and `+nopad` (rows not
// padded to 4 bytes), as `bmp+8bit`.

export type LayoutBase = 'normal' | 'bmp' | 'planar';

export interface LayoutParts {
  base: LayoutBase;
  /** BMP only: 8-bit, through a 256-color palette. */
  palette: boolean;
  /** BMP only: rows padded to a multiple of 4 bytes (the format's own). */
  padding: boolean;
}

/** The three layouts, with the labels and tooltips the pickers show. */
export const LAYOUT_CHOICES: [LayoutBase, string, string][] = [
  ['normal', 'Normal', 'Normal: top-down rows of red, green, blue, as the photo is held'],
  ['bmp', 'BMP', 'BMP: as a Windows bitmap holds pixels: rows bottom-up, blue-green-red, rows padded'],
  ['planar', 'Planar', 'Planar: all the red, then all the green, then all the blue'],
];

/** Every written form, for the per-jam picker. */
export const LAYOUTS = ['normal', 'bmp', 'bmp+nopad', 'bmp+8bit', 'bmp+8bit+nopad', 'planar'];

export function parseLayout(s: string | undefined): LayoutParts {
  const [base, ...opts] = (s ?? 'normal').split('+');
  if (base === 'bmp') return { base, palette: opts.includes('8bit'), padding: !opts.includes('nopad') };
  return { base: base === 'planar' ? 'planar' : 'normal', palette: false, padding: true };
}

export function layoutName(p: LayoutParts): string {
  if (p.base !== 'bmp') return p.base;
  return `bmp${p.palette ? '+8bit' : ''}${p.padding ? '' : '+nopad'}`;
}

/** A layout for people: "BMP, 8-bit, no padding". */
export function layoutLabel(s: string | undefined): string {
  const p = parseLayout(s);
  const base = LAYOUT_CHOICES.find(([b]) => b === p.base)?.[1] ?? 'Normal';
  if (p.base !== 'bmp') return base;
  return [base, ...(p.palette ? ['8-bit'] : []), ...(p.padding ? [] : ['no padding'])].join(', ');
}
