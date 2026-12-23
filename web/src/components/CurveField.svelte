<!-- RX-UI: the curve editor, also in photoRx, drifted. -->
<script lang="ts">
  // The curve editor for the `curves` adjustment, as in Photoshop or
  // Lightroom: input runs left to right, output bottom to top. Every change
  // takes a deliberate gesture (Phil, 2026-11-28):
  //
  //   - tap the line to add a point on it, leaving the shape as it was;
  //     tap anywhere else in the box to add one there, bending the curve;
  //   - drag a point to move it (the ends too: pulling the first point up
  //     lifts the blacks);
  //   - double-tap a point to remove it;
  //   - hold a point to mark it with a ring. While any are marked, a tap on
  //     a point marks or unmarks it, the trash removes them all, and a tap
  //     on empty space clears the marks. With a mouse, shift-click marks.
  //
  // Only the points take the touch for themselves (touch-action: none on
  // their handles). A swipe that starts anywhere else in the box scrolls
  // the card as usual, and the browser's pointercancel says it was not a
  // tap; so scrolling past the editor no longer adds points.
  //
  // With `eq` it edits the `eq` effect's gain curve (0.5.0) the same way,
  // with other axes: across, the size of detail (broad at the left, fine at
  // the right); up, gain, with no change along the middle. Its ends stay at
  // the edges and move only up and down, and there is no histogram.
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import {
    curveFn,
    eqDb,
    eqSize,
    formatCurve,
    formatDb,
    formatSize,
    parseCurve,
    withPoint,
    withoutPoints,
    type CurvePoint,
  } from '../lib/curve';
  import { app } from '../lib/app.svelte';
  import type { Histogram } from '../lib/api';
  import { countsFor, histogramPath } from '../lib/histogram';

  let {
    uid,
    text,
    eq = false,
    channel = 'rgb',
    ghosts = [],
    oninput,
    onchange,
  }: {
    /** The step, for its histogram. */
    uid: string;
    text: string;
    /** The `eq` effect's gain curve rather than a tone curve. */
    eq?: boolean;
    /** Which channel's histogram shows behind the curve (Curves' open tab). */
    channel?: string;
    /** The step's other changed curves, drawn faintly behind this one
     *  (Curves' tabs, option 4B); only this one takes touches. */
    ghosts?: { text: string; channel: string }[];
    /** Live change while dragging. */
    oninput: (v: string) => void;
    /** A finished change, recorded in history. */
    onchange: (v: string) => void;
  } = $props();

  /** The curve that changes nothing: a diagonal, or for eq a flat middle. */
  const IDENTITY: CurvePoint[] = $derived(
    eq
      ? [
          [0, 128],
          [255, 128],
        ]
      : [
          [0, 0],
          [255, 255],
        ],
  );
  const points = $derived(parseCurve(text) ?? IDENTITY);
  /** Vertical lines in eighths; horizontal ones too, or for eq every 6 dB
   * (32 steps), stronger every 12. */
  const VGRID = [1, 2, 3, 4, 5, 6, 7].map((k) => ({ at: (k * 255) / 8, major: k % 2 === 0 }));
  const HGRID = $derived(
    eq ? [1, 2, 3, 5, 6, 7].map((k) => ({ at: k * 32, major: k % 2 === 0 })) : VGRID,
  );

  /** The current point: filled, its numbers shown. */
  let selected = $state(-1);
  const sel = $derived(selected >= 0 && selected < points.length ? points[selected] : null);
  /** Points marked by holding them, for the trash. */
  let marked = $state<number[]>([]);
  /** Marks still in range (an undo can take points away under them). */
  const marks = $derived(marked.filter((i) => i < points.length));
  /** The point under a finger right now. */
  let pressed = $state(-1);

  /** A curve as an SVG path, sampled every two input steps. */
  function pathOf(pts: CurvePoint[]): string {
    const f = curveFn(pts);
    let d = '';
    for (let x = 0; x <= 256; x += 2) {
      const xi = Math.min(x, 255);
      d += `${d ? 'L' : 'M'}${xi},${(255 - f(xi)).toFixed(2)}`;
    }
    return d;
  }
  const path = $derived(pathOf(points));
  /** The other changed curves, as faint paths in their channel's color. */
  const ghostPaths = $derived(
    ghosts.flatMap((g) => {
      const pts = parseCurve(g.text);
      return pts ? [{ d: pathOf(pts), channel: g.channel }] : [];
    }),
  );

  // The histogram of the picture reaching this step, behind the curve, as
  // in Photoshop: refreshed a moment after each new preview, since the
  // steps before this one may have changed it.
  let hist = $state<Histogram | null>(null);
  let histTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void app.imageRevision;
    void app.doc?.id;
    clearTimeout(histTimer);
    // A gain against size has nothing for a histogram to show.
    if (eq) return;
    histTimer = setTimeout(async () => {
      hist = await app.histogram(uid);
    }, 250);
    return () => clearTimeout(histTimer);
  });

  /** The histogram as a filled shape under a 255 x 255 box. */
  const histPath = $derived(hist ? histogramPath(countsFor(hist, channel), 255) : '');

  let box: HTMLDivElement;
  let svg: SVGSVGElement;

  // The view box has a margin, so points at the edges are not cut off.
  const PAD = 6;
  const SPAN = 255 + 2 * PAD;
  /** A point's place in the box, in percent each way, for its handle. */
  const place = (v: number) => ((v + PAD) / SPAN) * 100;

  /** How far a press may wander, in screen pixels, and still be a tap. */
  const SLOP = 6;
  /** How long a hold takes to mark a point. */
  const HOLD_MS = 450;
  /** How close two taps on one point must be to remove it. */
  const DOUBLE_MS = 350;

  /** The press in progress: on point `i`, or on empty space (-1). */
  let press: { id: number; i: number; x: number; y: number; moved: boolean; held: boolean; changed: boolean } | null =
    null;
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  /** The last tap on a point, to spot a double tap. */
  let lastTap = { i: -1, t: 0 };

  /**
   * A pointer position in curve units, 0..255 each way. The SVG's own
   * screen transform maps it, so letterboxing inside a box that is not
   * quite square cannot shift it.
   */
  function at(e: PointerEvent): CurvePoint {
    const m = svg.getScreenCTM();
    const q = m ? new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse()) : { x: 0, y: 255 };
    return [Math.min(255, Math.max(0, q.x)), Math.min(255, Math.max(0, 255 - q.y))];
  }

  function down(e: PointerEvent) {
    // One finger at a time; a second is ignored.
    if (press || e.button !== 0) return;
    const handle = (e.target as Element).closest<HTMLElement>('[data-i]');
    const i = handle ? Number(handle.dataset.i) : -1;
    press = { id: e.pointerId, i, x: e.clientX, y: e.clientY, moved: false, held: false, changed: false };
    // Empty space: only a tap in waiting. The browser may still scroll.
    if (i < 0) return;
    e.preventDefault();
    box.setPointerCapture(e.pointerId);
    pressed = i;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      if (!press || press.moved) return;
      press.held = true;
      toggleMark(press.i);
      navigator.vibrate?.(10);
    }, HOLD_MS);
  }

  function move(e: PointerEvent) {
    if (!press || e.pointerId !== press.id) return;
    if (!press.moved && Math.hypot(e.clientX - press.x, e.clientY - press.y) < SLOP) return;
    press.moved = true;
    clearTimeout(holdTimer);
    // Empty space: no longer a tap. A hold that marked a point stays a mark.
    if (press.i < 0 || press.held) return;
    const [x, y] = at(e);
    const i = press.i;
    const pts = points.map((q) => [...q] as CurvePoint);
    // Inputs keep rising: a point stays strictly between its neighbors.
    // An eq curve's ends stay at the edges.
    const end = eq && (i === 0 || i === pts.length - 1);
    const lo = end ? pts[i][0] : i > 0 ? pts[i - 1][0] + 1 : 0;
    const hi = end ? pts[i][0] : i < pts.length - 1 ? pts[i + 1][0] - 1 : 255;
    pts[i] = [Math.min(hi, Math.max(lo, Math.round(x))), Math.round(y)];
    const v = formatCurve(pts);
    if (v !== text) {
      press.changed = true;
      selected = i;
      oninput(v);
    }
  }

  /** The press ends; `e` is null when the browser took it (a scroll). */
  function end(e: PointerEvent | null) {
    if (!press || (e && e.pointerId !== press.id)) return;
    const { i, moved, held, changed } = press;
    press = null;
    pressed = -1;
    clearTimeout(holdTimer);
    if (changed) onchange(text);
    if (!e || moved || held) return;
    if (i < 0) tapEmpty(at(e));
    else tapPoint(i, e.shiftKey);
  }

  function tapEmpty(p: CurvePoint) {
    lastTap = { i: -1, t: 0 };
    // With points marked, a tap away clears them, and adds nothing.
    if (marks.length) {
      marked = [];
      return;
    }
    const r = withPoint(points, p);
    if (!r) return;
    selected = r.index;
    onchange(formatCurve(r.pts));
  }

  function tapPoint(i: number, shift: boolean) {
    if (shift || marks.length) {
      toggleMark(i);
      return;
    }
    const now = performance.now();
    if (lastTap.i === i && now - lastTap.t < DOUBLE_MS) {
      lastTap = { i: -1, t: 0 };
      remove([i]);
      return;
    }
    lastTap = { i, t: now };
    selected = i;
  }

  function toggleMark(i: number) {
    marked = marks.includes(i) ? marks.filter((m) => m !== i) : [...marks, i];
  }

  /** Points that may go: any, but for eq not the ends. */
  const removable = (idxs: number[]) => (eq ? idxs.filter((i) => i > 0 && i < points.length - 1) : idxs);

  /** Remove points, keeping two at least. */
  function remove(idxs: number[]) {
    idxs = removable(idxs);
    if (!idxs.length) return;
    const left = withoutPoints(points, idxs);
    if (!left) return;
    onchange(formatCurve(left));
    selected = -1;
    marked = [];
  }

  /** What the trash takes: the marked points, else the current one. */
  const doomed = $derived(removable(marks.length ? marks : sel ? [selected] : []));
</script>

<div class="curve">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="box"
    class:grabbing={pressed >= 0}
    bind:this={box}
    role="application"
    aria-label="{eq
      ? 'Gain by size of detail'
      : 'Tone curve'}: tap to add a point; drag one to move it, double-tap to remove it, hold to mark several"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={end}
    onpointercancel={() => end(null)}
    oncontextmenu={(e) => e.preventDefault()}
  >
    <svg bind:this={svg} viewBox="{-PAD} {-PAD} {SPAN} {SPAN}" aria-hidden="true">
      <rect class="bg" x="0" y="0" width="255" height="255" rx="6" />
      {#if histPath}<path class="hist {channel}" d={histPath} />{/if}
      <!-- A grid to read the curve by, in eighths with stronger quarters.
           Only to look at: points do not snap to it. -->
      {#each VGRID as g (g.at)}
        <line class="grid" class:major={g.major} x1={g.at} y1="0" x2={g.at} y2="255" />
      {/each}
      {#each HGRID as g (g.at)}
        <line class="grid" class:major={g.major} x1="0" y1={255 - g.at} x2="255" y2={255 - g.at} />
      {/each}
      {#if eq}
        <line class="diag" x1="0" y1="127" x2="255" y2="127" />
      {:else}
        <line class="diag" x1="0" y1="255" x2="255" y2="0" />
      {/if}
      {#each ghostPaths as g (g.channel)}<path class="ghost {g.channel}" d={g.d} />{/each}
      <path class="line" d={path} />
      {#each points as [x, y], i (i)}
        {#if marks.includes(i)}<circle class="ring" cx={x} cy={255 - y} r="11" />{/if}
        <circle
          class="pt"
          class:on={i === selected}
          cx={x}
          cy={255 - y}
          r={i === pressed ? 7.5 : i === selected ? 7 : 5.5}
        />
      {/each}
    </svg>
    <!-- A fingertip-sized handle over each point: the only places that keep
         the touch from scrolling. -->
    {#each points as [x, y], i (i)}
      <div class="handle" data-i={i} style:left="{place(x)}%" style:top="{100 - place(y)}%"></div>
    {/each}
  </div>
  <div class="info">
    {#if marks.length}
      <span class="v">{marks.length}</span>
      <span class="dim">marked</span>
    {:else if sel && eq}
      <span class="dim">Size</span> <span class="v">{formatSize(eqSize(sel[0]))} px</span>
      <span class="dim">Gain</span> <span class="v">{formatDb(eqDb(sel[1]))} dB</span>
    {:else if sel}
      <span class="dim">In</span> <span class="v">{sel[0]}</span>
      <span class="dim">Out</span> <span class="v">{sel[1]}</span>
    {:else if eq}
      <span class="dim">Broad at the left, fine at the right. Up boosts, down cuts.</span>
    {:else}
      <span class="dim">Tap to add a point. Double-tap one to remove it; hold to mark several.</span>
    {/if}
    {#if doomed.length}
      <span class="grow"></span>
      <button
        class="icon"
        onclick={() => remove(doomed)}
        disabled={points.length - doomed.length < 2}
        aria-label={doomed.length > 1 ? 'Remove the marked points' : 'Remove this point'}
        title={doomed.length > 1 ? 'Remove the marked points' : 'Remove this point'}
      >
        <Trash2 size={17} strokeWidth={1.75} />
      </button>
    {/if}
  </div>
</div>

<style>
  .curve {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* A little smaller than the card, so the editor and its row of numbers
     fit on a phone's half-height sheet (Phil, 2026-11-28). */
  .box {
    position: relative;
    width: min(100%, 256px);
    aspect-ratio: 1;
    align-self: center;
    /* Scrolls and pinches as the page does; only the handles opt out. */
    touch-action: manipulation;
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
    cursor: crosshair;
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .handle {
    position: absolute;
    width: 30px;
    height: 30px;
    margin: -15px 0 0 -15px;
    border-radius: 50%;
    touch-action: none;
    cursor: grab;
  }

  .box.grabbing,
  .box.grabbing .handle {
    cursor: grabbing;
  }

  .bg {
    fill: var(--fill);
  }

  /* The dim text color, not the hairline one: hairlines are tuned to
     barely show against a card, and the curve's fill is close to it. */
  .grid {
    stroke: var(--fg-dim);
    stroke-width: 0.6;
    opacity: 0.3;
  }

  .grid.major {
    stroke-width: 0.9;
    opacity: 0.5;
  }

  .hist {
    fill: var(--fg-dim);
    opacity: 0.22;
  }

  /* Muted Gruvbox for one channel. */
  .hist.red {
    fill: #cc241d;
  }

  .hist.green {
    fill: #98971a;
  }

  .hist.blue {
    fill: #458588;
  }

  .diag {
    stroke: var(--fg-dim);
    stroke-width: 0.75;
    stroke-dasharray: 3 4;
    opacity: 0.6;
  }

  /* Another tab's curve: thin and faint, in its channel's color. */
  .ghost {
    fill: none;
    stroke: var(--fg-dim);
    stroke-width: 1.25;
    stroke-linejoin: round;
    opacity: 0.55;
  }

  .ghost.red {
    stroke: #cc241d;
  }

  .ghost.green {
    stroke: #98971a;
  }

  .ghost.blue {
    stroke: #458588;
  }

  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.25;
    stroke-linejoin: round;
  }

  .pt {
    fill: var(--card);
    stroke: var(--accent);
    stroke-width: 2;
  }

  .pt.on {
    fill: var(--accent);
  }

  /* A marked point's ring. */
  .ring {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
    animation: ring-in 0.15s ease-out;
  }

  @keyframes ring-in {
    from {
      opacity: 0;
    }
  }

  .info {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    font-size: 0.85rem;
  }

  .v {
    font-variant-numeric: tabular-nums;
    min-width: 2.2em;
  }

  .grow {
    flex: 1;
  }

  @media (prefers-reduced-motion: reduce) {
    .ring {
      animation: none;
    }
  }
</style>
