// What a render did, jam by jam, for the opened bottom bar (Readout.svelte).
// Every number here was measured by the server on that render.

/** The `X-Jams` header: jams kept from the cache, all of them, and the ms of
 *  each one that ran, in order after the kept ones. */
export interface JamTimes {
  kept: number;
  total: number;
  ms: number[];
}

/** Reads `3/5 412.0,1204.3`; null when absent or not understood. */
export function parseJams(header: string | null): JamTimes | null {
  const m = /^(\d+)\/(\d+)(?: ([\d.,]*))?$/.exec(header?.trim() ?? '');
  if (!m) return null;
  const ms = (m[3] ?? '').split(',').filter(Boolean).map(Number);
  if (ms.some(Number.isNaN)) return null;
  return { kept: Number(m[1]), total: Number(m[2]), ms };
}

/** A jam as it was named and numbered when the render was asked for. */
export interface JamName {
  /** Its place in the list, from 1 (jams switched off keep theirs). */
  n: number;
  name: string;
  effect: string;
}

export interface Render {
  /** The whole request, in ms; for one that was stopped, when. */
  ms: number;
  exact: boolean;
  /** Stopped at its time limit. */
  heavy: boolean;
  /** Shown again from the browser's memory: nothing ran. */
  remembered: boolean;
  jams: JamName[];
  times: JamTimes | null;
  /** What to ask the server for its bytes by (lib/machine.ts). */
  id: number | null;
}

export interface Row extends JamName {
  /** `ran` has `ms`; the others say why they have none. */
  state: 'ran' | 'kept' | 'stopped' | 'waiting';
  ms: number | null;
  /** Its bar's length, 0 to 1 of the slowest. */
  share: number;
  slowest: boolean;
}

/** The jams' rows, or none when the times do not belong to these jams. */
export function rows(r: Render): Row[] {
  const t = r.times;
  if (!t || t.total !== r.jams.length) return [];
  const max = Math.max(0, ...t.ms);
  const slowest = t.ms.length > 1 ? t.ms.indexOf(max) : -1;
  return r.jams.map((jam, i) => {
    const at = i - t.kept;
    const ms = at >= 0 ? (t.ms[at] ?? null) : null;
    const state = at < 0 ? 'kept' : ms !== null ? 'ran' : at === t.ms.length ? 'stopped' : 'waiting';
    return { ...jam, state, ms, share: ms !== null && max > 0 ? ms / max : 0, slowest: at >= 0 && at === slowest };
  });
}

/** What the total holds besides the jams: fitting, encoding, any wait. */
export function rest(r: Render): number | null {
  if (r.heavy || !r.times) return null;
  return Math.max(0, r.ms - r.times.ms.reduce((a, b) => a + b, 0));
}

/** A time as shown. Under half a millisecond is not nothing. */
export const shownMs = (ms: number): string => (ms < 0.5 ? '<1 ms' : `${Math.round(ms)} ms`);

export function headline(r: Render): string {
  if (r.remembered) return 'Remembered';
  return r.heavy ? `Stopped at ${Math.round(r.ms / 1000)} s` : `${r.ms} ms`;
}

export function subline(r: Render): string {
  if (r.remembered) return `exact, made earlier in ${r.ms} ms`;
  if (r.heavy) return `too heavy ${r.exact ? 'to show exactly' : 'live'}; export works`;
  const how = r.exact ? 'exact' : 'approximate';
  const t = r.times;
  if (!t) return how;
  if (t.total === 0) return `${how}, no jams`;
  const ran = t.ms.length;
  if (ran === 0) return `${how}, no jam had to run`;
  if (ran < t.total) return `${how}, ${ran} of ${t.total} jams ran`;
  return `${how}, ${ran === 1 ? 'the one jam ran' : `all ${ran} jams ran`}`;
}

/** The server's words for a render that ran out of time ("too heavy to preview
 *  live (over 5 s); export still works"), as a title and a line under it. */
export function heavyWords(message: string): { title: string; detail: string } {
  const [, what, seconds] = /^(.*?)(?: \(over (\d+) s\); export still works)?$/s.exec(message)!;
  return {
    title: what.charAt(0).toUpperCase() + what.slice(1),
    detail: seconds ? `Stopped after ${seconds} s. Export still works.` : '',
  };
}
