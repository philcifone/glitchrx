// Straighten and perspective in the setlist's `[frame]`, and what lies on the
// photo moving with it.
//
// A tilt is of the finished picture, or with `on: 'photo'`, of the photo
// before the jams. Then the crop, the masks, the pulls and the pieces all lie
// on the tilted photo, so when that tilt changes they move with it, as they do
// for a quarter turn (turn.ts), and each still covers what it did.
//
// Straightening alone turns and enlarges the picture, and everything keeps its
// shape exactly. Perspective bends shapes that a setlist has no way to say:
//   - strokes, paths, gradients and pins are points, and move exactly
//   - a rectangle becomes a path of its four corners, also exact
//   - an ellipse, and sizes (a brush, a feather), take the nearest there is:
//     as the picture is stretched at their middle

import { letters, type Text } from 'rx-ui/letters';
import { turnFill, type Figure } from 'rx-ui/paper';
import { LEVEL, invert, isLevel, mapPoint, mul, tiltMatrix, turnTilt, type Mat, type Tilt } from 'rx-ui/tilt';
import { nextTurns, type TurnDir } from './turn';
import type { Frame, Lists, Mask, MaskOp, PullMark, StepState } from './types';

/** A frame from storage or a file, in range; none when it is level. */
export function cleanFrame(f: Frame | null | undefined): Frame | undefined {
  const num = (v: unknown, most: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(most, Math.max(-most, v)) : 0);
  const turns = f?.turns === 1 || f?.turns === 2 || f?.turns === 3 ? f.turns : 0;
  return frameOf(turns, { angle: num(f?.angle, 45), vertical: num(f?.vertical, 100), horizontal: num(f?.horizontal, 100) }, f?.on === 'photo');
}

/** The frame that says this, with nothing in it that says nothing. */
export function frameOf(turns: number, t: Tilt, onPhoto: boolean): Frame | undefined {
  const f: Frame = {
    ...(turns ? { turns } : {}),
    ...(t.angle ? { angle: t.angle } : {}),
    ...(t.vertical ? { vertical: t.vertical } : {}),
    ...(t.horizontal ? { horizontal: t.horizontal } : {}),
    ...(onPhoto && !isLevel(t) ? { on: 'photo' as const } : {}),
  };
  return Object.keys(f).length ? f : undefined;
}

/** The frame's angle and tilts. */
export const tiltOf = (f: Frame | undefined): Tilt => ({ angle: f?.angle ?? 0, vertical: f?.vertical ?? 0, horizontal: f?.horizontal ?? 0 });

/** The tilt the photo gets before the jams. */
export const photoTilt = (f: Frame | undefined): Tilt => (f?.on === 'photo' ? tiltOf(f) : LEVEL);

/** Whether the finished picture is tilted. */
export const tiltsResult = (f: Frame | undefined): boolean => f?.on !== 'photo' && !isLevel(tiltOf(f));

/** The frame after a quarter turn of the photo: its tilts turn with it. */
export const turnFrame = (f: Frame | undefined, dir: TurnDir): Frame | undefined =>
  frameOf(nextTurns(f?.turns ?? 0, dir), turnTilt(tiltOf(f), dir), f?.on === 'photo');

// ---------------------------------------------------------------------------
// Moving with the photo

type Point = [number, number];

/** What moves: a setlist's jams, or the editor's, and all they use. */
interface Placed extends Lists {
  steps: Pick<StepState, 'mask' | 'pull' | 'text' | 'shape'>[];
  groups?: object[];
}

const round = (v: number, places: number) => Number(v.toFixed(places)) + 0;
/** The engine takes positions a little outside the photo, not far. */
const near = (v: number) => round(Math.min(5, Math.max(-4, v)), 6);

/** How the photo moves from one tilt to another, for places in shares of it. */
class Move {
  private m: Mat;
  private long: number;
  /** Turned and enlarged alone: every shape keeps its own. In degrees. */
  private turned: number | null;

  constructor(
    from: Tilt,
    to: Tilt,
    private size: { w: number; h: number },
  ) {
    const { w, h } = size;
    this.m = mul(tiltMatrix(to, w, h), invert(tiltMatrix(from, w, h))!);
    this.long = Math.max(w, h);
    const flat = ![from, to].some((t) => t.vertical || t.horizontal);
    this.turned = flat ? to.angle - from.angle : null;
  }

  private pixel([x, y]: Point): Point {
    return mapPoint(this.m, x * this.size.w, y * this.size.h);
  }

  point = (p: Point): Point => {
    const [x, y] = this.pixel(p);
    return [near(x / this.size.w), near(y / this.size.h)];
  };

  flat = (points: number[]): number[] => {
    const out: number[] = [];
    for (let i = 0; i + 1 < points.length; i += 2) out.push(...this.point([points[i], points[i + 1]]));
    return out;
  };

  /** How one pixel to the right, and one down, move at `p`. */
  private stretch(p: Point): [Point, Point] {
    const { w, h } = this.size;
    const at = this.pixel(p);
    const by = (dx: number, dy: number): Point => {
      const q = this.pixel([p[0] + dx / w, p[1] + dy / h]);
      return [q[0] - at[0], q[1] - at[1]];
    };
    return [by(1, 0), by(0, 1)];
  }

  /** How much larger things are at `p`. */
  scale(p: Point): number {
    const [a, b] = this.stretch(p);
    return Math.sqrt(Math.abs(a[0] * b[1] - a[1] * b[0]));
  }

  /** The middle of a flat list of points: where its sizes are measured. */
  middle(points: number[]): Point {
    const n = points.length / 2;
    let [x, y] = [0, 0];
    for (let i = 0; i < points.length; i += 2) [x, y] = [x + points[i] / n, y + points[i + 1] / n];
    return n ? [x, y] : [0.5, 0.5];
  }

  /** A rectangle's or an ellipse's two half sides, in pixels. */
  private halves(op: Box): [Point, Point] {
    const a = ((op.angle ?? 0) * Math.PI) / 180;
    const [w, h] = op.size.map((v) => (v * this.long) / 2);
    return [[w * Math.cos(a), w * Math.sin(a)], [-h * Math.sin(a), h * Math.cos(a)]];
  }

  box(op: Extract<MaskOp, { shape: 'rect' | 'ellipse' }>): MaskOp {
    const center = this.point(op.center);
    if (this.turned !== null) {
      const s = this.scale(op.center);
      return { ...op, center, size: op.size.map((v) => side(v * s)) as Point, ...turnedBy(op.angle, this.turned) };
    }
    const [u, v] = this.halves(op);
    if (op.shape === 'rect') {
      const { shape: _s, center: c, size: _z, angle: _a, ...rest } = op;
      const { w, h } = this.size;
      const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([i, j]) =>
        this.point([c[0] + (i * u[0] + j * v[0]) / w, c[1] + (i * u[1] + j * v[1]) / h]),
      );
      return { ...rest, shape: 'path', points: corners };
    }
    // The ellipse those half sides stretch into: its axes are where the
    // stretched circle is longest and shortest (a 2 x 2 matrix's SVD).
    const [a, b] = this.stretch(op.center);
    const go = ([x, y]: Point): Point => [x * a[0] + y * b[0], x * a[1] + y * b[1]];
    const [p, q] = [go(u), go(v)];
    const [e, f, g, h] = [(p[0] + q[1]) / 2, (p[0] - q[1]) / 2, (p[1] + q[0]) / 2, (p[1] - q[0]) / 2];
    const [sum, less] = [Math.hypot(e, h), Math.hypot(f, g)];
    const angle = ((Math.atan2(g, f) + Math.atan2(h, e)) / 2) * (180 / Math.PI);
    const size = [sum + less, Math.abs(sum - less)].map((v) => side((2 * v) / this.long)) as Point;
    return { ...op, center, size, angle: round(angle, 2) };
  }

  /** The middle of a text's box, in shares. */
  private textMiddle(t: Text): Point {
    const lines = letters.of(t)?.sketch.height ?? 1.2;
    return [t.at[0] + (t.width * this.long) / 2 / this.size.w, t.at[1] + (lines * t.size * this.long) / 2 / this.size.h];
  }

  /** Words stay upright: they keep their middle, and grow with the photo. */
  text = <T extends Text>(t: T): T => {
    const was = this.textMiddle(t);
    const [x, y] = this.point(was);
    const s = this.scale(was);
    const next = { ...t, size: round(t.size * s, 5), width: round(t.width * s, 5) };
    const off = [was[0] - t.at[0], was[1] - t.at[1]].map((v) => v * s);
    return { ...next, at: [near(x - off[0]), near(y - off[1])] };
  };

  /** A drawn shape moves as a mask's does, its border and its gradient with it. */
  figure = (f: Figure): Figure => {
    const at = this.at(f as MaskOp);
    const next = this.shape(f as MaskOp) as Figure;
    return turnFill({ ...next, ...(f.line ? { line: round(Math.min(1, f.line * this.scale(at)), 5) } : {}) }, this.turned ?? this.angleAt(at));
  };

  /** Where a part's sizes are measured. */
  private at(op: MaskOp): Point {
    switch (op.shape) {
      case 'brush':
        return this.middle(op.stroke.flatMap((s) => s.points));
      case 'path':
        return this.middle(op.points.flatMap(([x, y]) => [x, y]));
      case 'linear':
      case 'radial':
        return this.middle([...op.from, ...op.to]);
      case 'rect':
      case 'ellipse':
        return op.center;
      case 'text':
        return this.textMiddle(op);
      default:
        return [0.5, 0.5];
    }
  }

  op = (op: MaskOp): MaskOp => {
    // The lengths every part has, no more than the engine takes.
    const s = this.scale(this.at(op));
    const lengths = ([['feather', 0.25], ['grow', 0.05], ['refine', 0.06]] as const).flatMap(([k, most]) =>
      op[k] ? [[k, round(Math.max(-most, Math.min(most, op[k] * s)), 5)]] : [],
    );
    return { ...this.shape(op), ...Object.fromEntries(lengths) };
  };

  private shape(op: MaskOp): MaskOp {
    switch (op.shape) {
      case 'brush':
        return { ...op, stroke: op.stroke.map((s) => ({ ...s, size: this.brush(s.size, s.points), points: this.flat(s.points) })) };
      case 'linear':
      case 'radial':
        return { ...op, from: this.point(op.from), to: this.point(op.to) };
      case 'rect':
      case 'ellipse':
        return this.box(op);
      case 'path':
        return { ...op, points: op.points.map(this.flat) };
      case 'color':
        return op.color ? { ...op, color: op.color.map((c) => ({ ...c, at: this.point(c.at) })) } : op;
      case 'text':
        return this.text(op);
      // Moved where they are kept, or nowhere.
      case 'brightness':
      case 'mask':
      case 'piece':
        return op;
    }
  }

  /** A brush's size, drawn along `points`. */
  brush(size: number, points: number[]): number {
    return round(Math.min(1, size * this.scale(this.middle(points))), 5);
  }

  mask = <M extends Mask>(m: M): M => (m.op ? { ...m, op: m.op.map(this.op) } : m);

  pull = (m: PullMark): PullMark =>
    'from' in m
      ? { ...m, size: this.brush(m.size, [...m.from, ...m.to]), from: this.point(m.from), to: this.point(m.to) }
      : { ...m, size: this.brush(m.size, m.points), points: this.flat(m.points) };

  /** A piece's copies are so far from it: where each lands is what moves. One
   *  flipped left to right is flipped about a line that has turned. */
  piece = (p: NonNullable<Lists['pieces']>[number]): NonNullable<Lists['pieces']>[number] => {
    const center = this.point(p.center);
    const flipped = 2 * (this.turned ?? this.angleAt(p.center));
    return {
      ...p,
      center,
      ...(p.copy
        ? {
            copy: p.copy.map((c) => {
              const to = this.point([p.center[0] + c.offset[0], p.center[1] + c.offset[1]]);
              return { ...c, offset: [round(to[0] - center[0], 6), round(to[1] - center[1], 6)] as Point, ...(c.flip ? turnedBy(c.angle, flipped) : {}) };
            }),
          }
        : {}),
    };
  };

  /** How far things are turned at `p`, in degrees. */
  private angleAt(p: Point): number {
    const [a, b] = this.stretch(p);
    return (Math.atan2(a[1] - b[0], a[0] + b[1]) * 180) / Math.PI;
  }
}

type Box = { size: [number, number]; angle?: number };

/** A side of a rectangle or an ellipse: no more than the engine takes. */
const side = (v: number) => round(Math.min(4, v), 6);

/** An angle in a setlist, turned; none is left out. */
function turnedBy(angle: number | undefined, by: number): { angle?: number } {
  const a = round((((((angle ?? 0) + by) % 360) + 540) % 360) - 180, 2);
  return a || angle !== undefined ? { angle: a } : {};
}

/**
 * A setlist's masks, pulls, pieces and group masks, drawn on a photo tilted
 * `from`, for the same photo tilted `to`. `size` is the photo's, upright.
 */
export function moveTilted<T extends Placed>(r: T, from: Tilt, to: Tilt, size: { w: number; h: number }): T {
  if (from.angle === to.angle && from.vertical === to.vertical && from.horizontal === to.horizontal) return r;
  const move = new Move(from, to, size);
  const holder = <H extends object>(h: H): H => ('mask' in h && h.mask ? { ...h, mask: move.mask(h.mask as Mask) } : h);
  return {
    ...r,
    steps: r.steps.map((s) => ({ ...holder(s), ...(s.pull?.length ? { pull: s.pull.map(move.pull) } : {}), ...(s.text ? { text: move.text(s.text) } : {}), ...(s.shape ? { shape: move.figure(s.shape) } : {}) })),
    ...(r.groups ? { groups: r.groups.map(holder) } : {}),
    ...(r.masks ? { masks: r.masks.map(move.mask) } : {}),
    ...(r.pieces ? { pieces: r.pieces.map(move.piece) } : {}),
  };
}
