// RX-UI: the histogram's counts, the same in photoRx.
// The finished picture's histogram, counted in the page from the picture it
// shows: every render brings a new one, so it follows a slider and asks the
// server for nothing. (Levels and Curves ask for the picture before them,
// which only the server has: lib/histogram.ts.)

export interface Counts {
  red: number[];
  green: number[];
  blue: number[];
  luma: number[];
  /** The share of the picture with nothing left: all black, and with a
   *  channel at its end. */
  low: number;
  high: number;
}

// The preview is a JPEG, which may miss an end by one level.
const LOW = 1;
const HIGH = 254;
const isLow = (r: number, g: number, b: number) => r <= LOW && g <= LOW && b <= LOW;
const isHigh = (r: number, g: number, b: number) => r >= HIGH || g >= HIGH || b >= HIGH;

/** RGBA pixels, counted. */
export function countPixels(px: ArrayLike<number>): Counts {
  const zeros = () => new Array<number>(256).fill(0);
  const c: Counts = { red: zeros(), green: zeros(), blue: zeros(), luma: zeros(), low: 0, high: 0 };
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = [px[i], px[i + 1], px[i + 2]];
    c.red[r]++;
    c.green[g]++;
    c.blue[b]++;
    c.luma[Math.round(0.2126 * r + 0.7152 * g + 0.0722 * b)]++;
    if (isLow(r, g, b)) c.low++;
    else if (isHigh(r, g, b)) c.high++;
  }
  const n = Math.max(1, px.length / 4);
  c.low /= n;
  c.high /= n;
  return c;
}

/** The marks over the photo: red where it is blown out, blue where black. */
export function markPixels(px: ArrayLike<number>, show: { low: boolean; high: boolean }): Uint8ClampedArray<ArrayBuffer> {
  const out = new Uint8ClampedArray(px.length);
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = [px[i], px[i + 1], px[i + 2]];
    const c = isLow(r, g, b) ? show.low && [131, 165, 220] : isHigh(r, g, b) && show.high && [251, 73, 52];
    if (!c) continue;
    [out[i], out[i + 1], out[i + 2], out[i + 3]] = [c[0], c[1], c[2], 255];
  }
  return out;
}

/**
 * Counts as SVG paths, 255 wide and 100 tall. Lightly smoothed, so it reads
 * as a shape and not as a comb, and with small humps lifted a little, so
 * they still show beside a tall one. What piles up at the two ends does not
 * flatten the rest.
 */
export function shapes(counts: number[][], reach = 92): string[] {
  const smooth = counts.map((v) =>
    v.map((at, i) => {
      if (i < 1 || i > 254) return at;
      let [sum, n] = [0, 0];
      for (let k = Math.max(1, i - 2); k <= Math.min(254, i + 2); k++, n++) sum += v[k];
      return sum / n;
    }),
  );
  const top = Math.max(1, ...smooth.flatMap((v) => v.slice(2, 254)));
  return smooth.map(
    (v) => `M0,100${v.map((n, i) => `L${i},${(100 - Math.min(1, Math.pow(n / top, 0.7)) * reach).toFixed(1)}`).join('')}L255,100Z`,
  );
}

/** What all three colors share: drawn gray, over them. */
export const shared = (c: Counts): number[] => c.red.map((r, i) => Math.min(r, c.green[i], c.blue[i]));

/**
 * A picture's own pixels, at most `most` across: no color conversion, so a
 * wide-color photo's ends are its own, and no averaging, so a small bright
 * spot stays at its end. Read through an image, as the page's security
 * policy allows pictures from memory but no requests for them.
 */
export async function readPixels(url: string, most: number): Promise<ImageData | null> {
  const img = new Image();
  img.src = url;
  await img.decode();
  const bitmap = await createImageBitmap(img, { colorSpaceConversion: 'none' });
  const k = Math.min(1, most / Math.max(bitmap.width, bitmap.height));
  const [w, h] = [Math.max(1, Math.round(bitmap.width * k)), Math.max(1, Math.round(bitmap.height * k))];
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(bitmap, 0, 0, w, h);
  bitmap.close();
  return ctx.getImageData(0, 0, w, h);
}
