// What the server says it is doing (`GET /api/machine`), for the opened
// bottom bar: a render's bytes as sound, memory, and the log's last lines.

/** Bytes of the stream, and the samples they are in the jam's encoding. */
export interface Side {
  bytes: number[];
  samples: number[];
}

/** A short stretch of the stream one jam ran on. */
export interface Heard {
  /** Whole pixels (R, G, B), not sound. */
  pixels: boolean;
  encoding: string;
  channels: number;
  layout: string;
  /** Bytes to a sample. */
  width: number;
  /** Which hit this is in, from 1, and how many there were. */
  window: number;
  windows: number;
  /** The whole stream, and where this starts, in bytes. */
  stream: number;
  at: number;
  changed: boolean;
  before: Side;
  after: Side;
  /** The wave: samples across half a row of the picture, `step` frames apart. */
  trace: { step: number; before: number[]; after: number[] };
}

export interface Signal {
  width: number;
  height: number;
  /** Jams kept from before; `jams` starts after them. */
  kept: number;
  /** Null for a jam that reads no stream (a pull, a 16-bit photo step). */
  jams: (Heard | null)[];
}

export interface Machine {
  signal: Signal | null;
  memory: { file: number; photo: number; jams: number; previews: number; previews_limit: number; fulls: number; full: number } | null;
  process: number | null;
  log: string[];
}

const CHANNELS = ['', 'mono', 'stereo', 'RGB'];

/** "s16le, mono, 36,000,000 samples", or what a pixel jam works on. */
export function format(h: Heard): string {
  const n = (x: number) => x.toLocaleString('en-US');
  if (h.pixels) return `pixels, ${n(h.stream / 3)} of them`;
  const layout = h.layout === 'normal' ? '' : `, ${h.layout} layout`;
  return `${h.encoding}, ${CHANNELS[h.channels] ?? `${h.channels} channels`}${layout}, ${n(Math.floor(h.stream / h.width))} samples`;
}

/** The bytes in groups of one sample (or pixel), in hex. */
export function hex(bytes: number[], group: number): string[] {
  const out: string[] = [];
  for (let i = 0; i + group <= bytes.length; i += group) {
    out.push(bytes.slice(i, i + group).map((b) => b.toString(16).padStart(2, '0')).join(' '));
  }
  return out;
}

/** A sample as shown: always a sign and four places, so they line up. */
export const level = (x: number): string => `${x < 0 ? '-' : '+'}${Math.abs(x).toFixed(4)}`;

/** The part of the axis a wave is drawn on. */
export interface Axis {
  lo: number;
  hi: number;
}

/**
 * An axis that fits the samples, so a quiet wave is as tall as a loud one.
 * While they still fill enough of `was` it stays, so the wave moves as a
 * setting is dragged and the axis under it does not.
 */
export function axis(samples: number[], was?: Axis): Axis {
  if (!samples.length) return was ?? { lo: -1, hi: 1 };
  const lo = Math.min(...samples);
  const hi = Math.max(...samples);
  if (was && lo >= was.lo && hi <= was.hi && hi - lo >= 0.45 * (was.hi - was.lo)) return was;
  // Room to move in, and never so close that one step of 8 bits is a cliff.
  const half = Math.max(0.05, ((hi - lo) / 2) * 1.2);
  const mid = (lo + hi) / 2;
  return { lo: mid - half, hi: mid + half };
}

/** The first channel as an SVG path: full scale is 1 up and 1 down. */
export function wave(samples: number[], channels: number): string {
  const one = samples.filter((_, i) => i % channels === 0);
  const step = one.length > 1 ? 100 / (one.length - 1) : 0;
  return one.map((y, i) => `${i ? 'L' : 'M'}${+(i * step).toFixed(2)} ${+(-y).toFixed(4)}`).join('');
}

export interface LogLine {
  time: string;
  level: 'info' | 'warn' | 'error';
  text: string;
}

/** A log line in parts: the clock here, how loud, and the rest. */
export function logLine(line: string): LogLine {
  const m = /^(\d{4}-\d\d-\d\dT\S+Z)\s+([A-Z]+)\s+(.*)$/.exec(line);
  if (!m) return { time: '', level: 'info', text: line };
  const d = new Date(m[1]);
  const time = [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, '0')).join(':');
  return { time, level: m[2] === 'ERROR' ? 'error' : m[2] === 'WARN' ? 'warn' : 'info', text: m[3] };
}

/**
 * Runs of the same thing as one line, at the last one's time. A drag's
 * renders become `rendered preview x6, 10-21 ms`, so they do not push out
 * everything else; one alone keeps its details.
 */
export function foldLog(lines: LogLine[]): LogLine[] {
  const out: LogLine[] = [];
  let run = { key: '', n: 0, what: undefined as string | undefined, min: 0, max: 0 };
  for (const l of lines) {
    const m = l.level === 'info' ? /^rendered what="(\w+)".* ms=(\d+)/.exec(l.text) : null;
    const key = `${l.level} ${m ? `rendered ${m[1]}` : l.text}`;
    const ms = m ? Number(m[2]) : 0;
    if (run.key !== key) {
      run = { key, n: 1, what: m?.[1], min: ms, max: ms };
      out.push(l);
      continue;
    }
    run.n++;
    run.min = Math.min(run.min, ms);
    run.max = Math.max(run.max, ms);
    const took = run.min === run.max ? `${run.min}` : `${run.min}-${run.max}`;
    out[out.length - 1] = { ...l, text: run.what ? `rendered ${run.what} x${run.n}, ${took} ms` : `${l.text} x${run.n}` };
  }
  return out;
}
