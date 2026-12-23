// RX-UI: curve math, also in photoRx, drifted.
// Tone curves for the `curves` adjustment: the text form the core reads
// (`IN:OUT/IN:OUT/...`, 0 to 255, inputs rising) and the same monotone
// cubic the core draws through the points (Fritsch-Carlson), so the editor
// shows the curve the export will use. Drawing only: the server's table is
// what counts, so this needs no bit-exactness.

export type CurvePoint = [number, number];

/** The most points the core accepts. */
export const MAX_POINTS = 16;

/** Read `0:0/128:150/255:255`; null if it is not a valid curve. */
export function parseCurve(text: string): CurvePoint[] | null {
  const pts: CurvePoint[] = [];
  for (const part of text.split('/')) {
    const m = /^\s*(\d{1,3})\s*:\s*(\d{1,3})\s*$/.exec(part);
    if (!m) return null;
    const p: CurvePoint = [Number(m[1]), Number(m[2])];
    if (p[0] > 255 || p[1] > 255) return null;
    if (pts.length && p[0] <= pts[pts.length - 1][0]) return null;
    pts.push(p);
  }
  return pts.length >= 2 && pts.length <= MAX_POINTS ? pts : null;
}

export function formatCurve(pts: CurvePoint[]): string {
  return pts.map(([x, y]) => `${Math.round(x)}:${Math.round(y)}`).join('/');
}

/** Fritsch-Carlson tangents, as in the core's curves.rs. */
function tangents(p: CurvePoint[]): number[] {
  const n = p.length;
  const d = p.slice(1).map((q, k) => (q[1] - p[k][1]) / (q[0] - p[k][0]));
  const m = new Array<number>(n).fill(0);
  m[0] = d[0];
  m[n - 1] = d[n - 2];
  for (let k = 1; k < n - 1; k++) m[k] = d[k - 1] * d[k] > 0 ? (d[k - 1] + d[k]) / 2 : 0;
  for (let k = 0; k < n - 1; k++) {
    if (d[k] === 0) {
      m[k] = m[k + 1] = 0;
      continue;
    }
    const a = m[k] / d[k];
    const b = m[k + 1] / d[k];
    const s = a * a + b * b;
    if (s > 9) {
      const t = 3 / Math.sqrt(s);
      m[k] = t * a * d[k];
      m[k + 1] = t * b * d[k];
    }
  }
  return m;
}

/** A function giving the curve's output (0..255) at an input (0..255). */
export function curveFn(p: CurvePoint[]): (x: number) => number {
  const m = tangents(p);
  const n = p.length;
  return (x) => {
    if (x <= p[0][0]) return p[0][1];
    if (x >= p[n - 1][0]) return p[n - 1][1];
    let k = 0;
    while (x >= p[k + 1][0]) k++;
    const [x0, y0] = p[k];
    const [x1, y1] = p[k + 1];
    const h = x1 - x0;
    const t = (x - x0) / h;
    const t2 = t * t;
    const t3 = t2 * t;
    return (
      (2 * t3 - 3 * t2 + 1) * y0 + (t3 - 2 * t2 + t) * h * m[k] + (-2 * t3 + 3 * t2) * y1 + (t3 - t2) * h * m[k + 1]
    );
  };
}

// The `eq` curve (0.5.0) uses the same text and editor, read another way:
// across is the size of detail, from 4096 px at 0 to half a pixel at 255 on
// a log scale; up is gain, 128 no change, 3/16 dB per step (as eq.rs).

/** The size of detail, in pixels, at a place across an `eq` curve. */
export const eqSize = (x: number) => 2 ** (12 - (13 * x) / 255);

/** The gain in dB at a height on an `eq` curve. */
export const eqDb = (y: number) => (y - 128) * 0.1875;

/** A size for reading: whole pixels from 10 up, one decimal below. */
export const formatSize = (px: number) => (px >= 10 ? Math.round(px).toLocaleString('en-US') : px.toFixed(1));

/** A gain for reading, signed: +4.5, 0.0, -12.0. */
export const formatDb = (db: number) => `${db > 0 ? '+' : ''}${db.toFixed(1)}`;

const clamp255 = (v: number) => Math.min(255, Math.max(0, v));

/**
 * The curve with a point added for a tap at `p`. A tap within `snap` of
 * the line adds the point on it, leaving the shape as it was, ready to
 * drag; a tap anywhere else adds it where it landed, bending the curve to
 * it. Null when there is no room: the most points already, or that input
 * has one. `index` is where the new point sits.
 */
export function withPoint(pts: CurvePoint[], p: CurvePoint, snap = 14): { pts: CurvePoint[]; index: number } | null {
  // The nearest spot on the line, over the inputs within reach. Measuring
  // straight down alone would miss a tap just beside a steep stretch.
  const f = curveFn(pts);
  let best: CurvePoint = p;
  let dist = snap * snap;
  for (let x = Math.ceil(clamp255(p[0] - snap)); x <= Math.floor(clamp255(p[0] + snap)); x++) {
    const d = (x - p[0]) ** 2 + (f(x) - p[1]) ** 2;
    if (d < dist) {
      dist = d;
      best = [x, f(x)];
    }
  }
  const x = Math.round(clamp255(best[0]));
  const y = Math.round(clamp255(best[1]));
  if (pts.length >= MAX_POINTS || pts.some(([px]) => px === x)) return null;
  const next = [...pts, [x, y] as CurvePoint].sort((a, b) => a[0] - b[0]);
  return { pts: next, index: next.findIndex(([px]) => px === x) };
}

/** The curve without the points at `idxs`; null if fewer than two would be left. */
export function withoutPoints(pts: CurvePoint[], idxs: number[]): CurvePoint[] | null {
  const gone = new Set(idxs);
  const left = pts.filter((_, i) => !gone.has(i));
  return left.length >= 2 ? left : null;
}
