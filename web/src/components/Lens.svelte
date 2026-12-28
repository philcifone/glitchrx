<!-- RX-UI: the standing lens; photoRx's, with its own way of asking for the sharp part. -->
<!-- A lens that stands on the photo, showing what is under it at 100%: hold
     the zoom key to take it out, drag it anywhere, tap the key to put it away.
     It stays where it is left, so a slider (noise, sharpening) can be watched
     through it. While the photo is held for the original, it shows that.

     The picture enlarged fills it at once; its sharp part is laid on top when
     it comes, asked for as a zoomed view's is. rx-ui's Magnifier is the other
     one: it shows what a finger covers, and goes with it. -->
<script lang="ts">
  import * as api from '../lib/api';
  import { app, fractions } from '../lib/app.svelte';
  import { sameCanvas } from '../lib/canvas';
  import { LatestOnly } from '../lib/latest';
  import { lensPart, lensPlace, lensZoom, onPhoto } from '../lib/lens';
  import type { Geometry, Point, Rect, Size } from '../lib/view';

  let { g, src }: { g: Geometry; src: string } = $props();

  const size = $derived(Math.min(200, Math.max(150, g.box.w * 0.4)));
  const z = $derived(lensZoom(app.view, g));
  const place = $derived(lensPlace(app.lens ?? { x: 0.5, y: 0.5 }, app.view, g));
  const w = $derived(g.fit.w * z);
  const h = $derived(g.fit.h * z);
  /** Past 100%, photo pixels show as squares, as on the stage. */
  const pixelated = $derived(z > g.z100 * 1.01);

  // --- its sharp part ------------------------------------------------------
  // Cut from the full render the server keeps (or the original), so after an
  // edit's first it is quick to ask for at every move.

  const QUICK_MS = 250;

  interface Sharp {
    url: string;
    rect: Rect;
    /** The photo, the edit and the canvas it shows. */
    id: string;
    made: string;
    canvas: Size;
  }
  /** The edit's, and the original's beside it, so letting go of the photo
   *  brings the edit back at once. */
  let sharp = $state.raw<{ edit: Sharp | null; original: Sharp | null }>({ edit: null, original: null });
  const which = $derived(app.comparing ? 'original' : 'edit');
  const queue = new LatestOnly();
  let gone = false;
  const asked = { edit: '', original: '' };
  /** The last edit's first render was quick: its picture may show until the
   *  next one's comes. */
  let quick = $state(false);

  const recipe = $derived(app.stageRecipe);
  const made = $derived(JSON.stringify(recipe));
  const shown = $derived.by(() => {
    const s = sharp[which];
    return s && s.id === app.doc?.id && sameCanvas(s.canvas, app.shownCanvas) && (s.made === made || quick || app.comparing) ? s : null;
  });

  $effect(() => {
    const id = app.doc?.id;
    const canvas = app.stageSize;
    // After the stage's own renders: they need the same full picture, which
    // the server then has.
    if (id === undefined || !canvas || app.busy) return;
    const part = lensPart(place.u, size, z, g);
    const ratio = Math.min(app.box.dpr, 3);
    // No more pixels than the photo has there.
    const px = (share: number, css: number, all: number) => Math.max(16, Math.round(Math.min(share * css * ratio, share * all)));
    const [pw, ph] = [px(part.w, w, canvas.w), px(part.h, h, canvas.h)];
    const [sent, now, slot] = [recipe, made, which] as const;
    const key = JSON.stringify([id, part, pw, ph, now, slot]);
    if (key === asked[slot]) return;
    const fresh = sharp[slot]?.id !== id || sharp[slot]?.made !== now;
    const t = setTimeout(
      () => {
        asked[slot] = key;
        queue.request(async () => {
          try {
            const r = await api.lensPreview(id, sent, pw, ph, part, slot === 'original');
            // Null: another device's lens took over.
            if (!r?.crop) return void (asked[slot] = '');
            const url = URL.createObjectURL(r.blob);
            const img = new Image();
            img.src = url;
            await img.decode().catch(() => {});
            if (gone) return URL.revokeObjectURL(url);
            const old = sharp[slot];
            if (fresh && slot === 'edit') quick = r.ms < QUICK_MS;
            sharp = { ...sharp, [slot]: { url, rect: fractions(r.crop, canvas), id, made: now, canvas } };
            if (old) URL.revokeObjectURL(old.url);
          } catch (e) {
            // The soft picture stays. Too heavy, it is not tried again until
            // something changes.
            if (!(e instanceof api.TooHeavyError)) asked[slot] = '';
          }
        });
      },
      fresh && !quick ? 150 : 0,
    );
    return () => clearTimeout(t);
  });
  $effect(() => () => {
    gone = true;
    for (const s of [sharp.edit, sharp.original]) if (s) URL.revokeObjectURL(s.url);
  });

  // --- moving it -----------------------------------------------------------

  /** The finger on it, and where it took hold, from the lens's middle. */
  let grab = $state.raw<{ id: number; dx: number; dy: number } | null>(null);

  function to(p: Point) {
    app.lens = onPhoto(p, app.view, g);
  }
  // The stage under it must not take these for a pan or a hold.
  function down(e: PointerEvent) {
    e.stopPropagation();
    if (grab || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    grab = { id: e.pointerId, dx: place.at.x - e.clientX, dy: place.at.y - e.clientY };
  }
  function move(e: PointerEvent) {
    e.stopPropagation();
    if (e.pointerId === grab?.id) to({ x: e.clientX + grab.dx, y: e.clientY + grab.dy });
  }
  function up(e: PointerEvent) {
    e.stopPropagation();
    if (e.pointerId === grab?.id) grab = null;
  }
  function key(e: KeyboardEvent) {
    const by = e.shiftKey ? 40 : 8;
    const step = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] }[e.key];
    if (step) to({ x: place.at.x + step[0], y: place.at.y + step[1] });
    else return;
    // Escape is the app's (App.svelte), wherever the focus is.
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div
  class={['lens', { held: grab, pixelated }]}
  role="button"
  tabindex="0"
  aria-label="Magnifier: drag it, or move it with the arrow keys; Escape puts it away"
  style:width="{size}px"
  style:height="{size}px"
  style:left="{place.at.x - size / 2}px"
  style:top="{place.at.y - size / 2}px"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  onkeydown={key}
>
  <div class="picture" style:width="{w}px" style:height="{h}px" style:transform="translate({size / 2 - place.u.x * w}px, {size / 2 - place.u.y * h}px)">
    <img {src} alt="" draggable="false" style:width="100%" style:height="100%" />
    {#if shown}
      <img
        class="sharp"
        src={shown.url}
        alt=""
        draggable="false"
        style:left="{shown.rect.x * 100}%"
        style:top="{shown.rect.y * 100}%"
        style:width="{shown.rect.w * 100}%"
        style:height="{shown.rect.h * 100}%"
      />
    {/if}
  </div>
</div>

<style>
  .lens {
    position: absolute;
    z-index: 4;
    overflow: hidden;
    border-radius: 50%;
    /* The gray behind photos, past the picture's edge. */
    background: var(--stage);
    cursor: grab;
    touch-action: none;
    -webkit-touch-callout: none;
    box-shadow:
      0 0 0 2.5px white,
      0 3px 12px rgb(0 0 0 / 0.5);
  }
  .held {
    cursor: grabbing;
  }
  .lens:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
  }
  .picture {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    pointer-events: none;
  }
  img {
    position: absolute;
    left: 0;
    top: 0;
    max-width: none;
    display: block;
  }
  .pixelated .sharp {
    image-rendering: pixelated;
  }
</style>
