<!-- RX-UI: zoom and gestures; photoRx's ZoomStage.svelte, drifted. -->
<script lang="ts">
  // The preview stage: shows the latest render (or the original while
  // comparing) at the current zoom, takes the gestures on the photo, draws
  // the region band while one is dragged, and hosts the mask painter while
  // a step's mask is being edited. The preview settles to an exact render
  // by itself, so there is no button for that.
  //
  // Gestures (SPEC 9.6), the same with a finger or the mouse:
  // - a tap on a text or a shape: its card (or, on the canvas, the Canvas tab)
  // - a tap: full view and back (as in Photos), once it is clear the tap
  //   is not the first of two
  // - press and hold: the original, until released (as in Instagram)
  // - double tap, the zoom button in the panel or Z: fit to 100% and back
  // - two fingers: pinch to zoom, and pan; ctrl + wheel or a trackpad pinch
  //   zooms too
  // - zoomed in, one finger (or the middle mouse button) pans, so does the
  //   wheel
  // While masking or pulling, one finger works the mask tool or the pull
  // brush instead, and the zoom stays put between strokes; two fingers
  // still pinch and pan.
  //
  // Zoomed in, the picture underneath is the whole-photo preview enlarged
  // (soft), with a sharp patch on top: the visible part cut from the
  // full-resolution render, asked for once the view holds still.
  import { onMount, untrack } from 'svelte';
  import CropScreen from 'rx-ui/CropScreen.svelte';
  import { matrix3d } from 'rx-ui/tilt';
  import RecipePicker from './RecipePicker.svelte';
  import XMark from 'rx-ui/XMark.svelte';
  import Check from '@lucide/svelte/icons/check';
  import Save from '@lucide/svelte/icons/save';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { ago, recipeTitle } from '../lib/age';
  import { app } from '../lib/app.svelte';
  import { sameCanvas } from '../lib/canvas';
  import { photoRect } from 'rx-ui/mask';
  import { clampView, pan, pinch, placement, spread, wheelZoom, type Point, type Spread, type View } from '../lib/view';
  import MaskPainter from 'rx-ui/MaskPainter.svelte';
  import ClipMarks from './ClipMarks.svelte';
  import { clipping } from '../lib/clipping.svelte';
  import CollageStage from 'rx-ui/CollageStage.svelte';
  import PaperLayer from 'rx-ui/PaperLayer.svelte';
  import ThingLayer from 'rx-ui/ThingLayer.svelte';
  import ThingStage from 'rx-ui/ThingStage.svelte';
  import Lens from './Lens.svelte';
  import PullPainter from './PullPainter.svelte';
  import WorkingLine from './WorkingLine.svelte';
  import { work } from '../lib/work.svelte';

  let { onopen }: { onopen: () => void } = $props();
  let box: HTMLDivElement;
  /** What one finger does on the photo while a mask or a pull is drawn. */
  interface Painter {
    down(e: PointerEvent): void;
    move(e: PointerEvent): void;
    up(e: PointerEvent): void;
    cancel(): void;
    leave(): void;
  }
  let maskPainter = $state<ReturnType<typeof MaskPainter>>();
  let pullPainter = $state<ReturnType<typeof PullPainter>>();
  const painter = $derived<Painter | undefined>(app.pullTarget ? pullPainter : maskPainter);
  // Or a collage's copies, which take only what lands on them: one finger
  // beside them pans, or holds for the original, and two zoom.
  let copies = $state<ReturnType<typeof CollageStage>>();
  // So does an open text jam's box.
  let words = $state<ReturnType<typeof ThingStage>>();
  const tool = $derived<Pick<Painter, 'move' | 'up' | 'cancel' | 'leave'> | undefined>(copies ?? words ?? painter);
  const drawing = $derived(app.drawing);
  /** The cursor the painter asks for while masking. */
  let paintCursor = $state('default');

  onMount(() => {
    // Tell the app how big the preview area is, so renders fit it.
    const ro = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      app.setViewport(Math.round(width), Math.round(height), window.devicePixelRatio || 1);
    });
    ro.observe(box);
    // Listeners that must be able to cancel: Svelte adds wheel listeners as
    // passive. Safari's own pinch events would zoom the whole page.
    const noPageZoom = (e: Event) => e.preventDefault();
    box.addEventListener('wheel', wheel, { passive: false });
    box.addEventListener('gesturestart', noPageZoom);
    box.addEventListener('gesturechange', noPageZoom);
    return () => {
      ro.disconnect();
      box.removeEventListener('wheel', wheel);
      box.removeEventListener('gesturestart', noPageZoom);
      box.removeEventListener('gesturechange', noPageZoom);
    };
  });

  const g = $derived(app.geometry);
  /** Where the picture sits on the stage, in CSS pixels. */
  const rect = $derived(g ? placement(app.view, g) : { x: 0, y: 0, w: 0, h: 0 });
  /** The canvas it lies on, drawn here and not by the server. Out of the way
   *  while the original is held up. */
  const paper = $derived(app.comparing ? undefined : app.stagePaper);
  const maskRect = $derived(app.maskFrame ? photoRect(rect, app.maskFrame) : rect);
  const shown = $derived(app.comparing && app.originalUrl ? app.originalUrl : app.imageUrl);
  /** The sharp patch to lay on top, if it is current. */
  const patch = $derived(
    !app.zoomed
      ? null
      : app.comparing
        ? sameCanvas(app.originalCrop?.canvas, app.stageSize)
          ? app.originalCrop
          : null
        : app.crop && app.crop.rev >= Math.max(app.imageRevision, app.justCropped?.rev ?? 0)
          ? app.crop
          : null,
  );
  /** The patch of a new crop or turn came before the whole picture did:
   *  shown alone, since it does not lie on the old one. */
  const ahead = $derived(!!patch && !sameCanvas(patch.canvas, app.shownCanvas));
  const shownCanvas = $derived(ahead ? patch!.canvas : app.shownCanvas);
  /** Where the picture on screen sits: in its own shape, until the render of
   *  a new crop, turn or undo replaces it (`rect` is already the new one's). */
  const shownRect = $derived.by(() => {
    const sg = app.geometryOf(shownCanvas);
    return sg ? placement(clampView(app.view, sg), sg) : rect;
  });
  // A mask, a pull or a piece on a tilted result: the stage goes level for
  // it, and tilts again after.
  let level = untrack(() => app.unframed);
  $effect(() => {
    if (app.unframed === level) return;
    level = app.unframed;
    untrack(() => app.redraw());
  });

  // The working line (WorkingLine.svelte) shows while a render or an
  // opening is under way, by its own timing rules.
  $effect(() => {
    if (app.busy || app.working) return work.begin();
  });

  // Sharpen-in (from photoRx 0.14.0, D-80): the first sharp patch after
  // zooming in, or after a change, comes into focus out of the soft
  // picture under it instead of popping in. Later ones, while panning,
  // just replace each other.
  let lastPatchUrl: string | null = null;
  let freshPatch = $state<string | null>(null);
  $effect(() => {
    const url = patch?.url ?? null;
    if (url && !lastPatchUrl) freshPatch = url;
    lastPatchUrl = url;
  });

  /** Past 100%, photo pixels show as squares rather than blurred. */
  const pixelated = $derived(!!g && app.view.z > g.z100 * 1.01);

  // -------------------------------------------------------------------------
  // Gestures. The stage captures each pointer, so a drag that leaves it
  // still ends here.

  const HOLD_MS = 250; // press this long for the original
  const SLOP = 8; // pixels a tap may wander
  const PAINT_SLOP = 3; // and a finger about to paint: a short stroke is a stroke
  const PAINT_HOLD_MS = 450; // longer, so a slow start still paints
  const DOUBLE_TAP_MS = 300;

  type Gesture =
    | { kind: 'press'; start: Point; timer: number } // a tap, a hold, or the start of a pan
    | { kind: 'wait'; start: Point; timer: number; e: PointerEvent } // mask hidden: a hold, or paint
    | { kind: 'pan'; last: Point }
    | { kind: 'hold' } // showing the original
    | { kind: 'paint' } // the mask painter has it
    | { kind: 'pair' } // two fingers on a collage's copy
    | { kind: 'pinch'; last: Spread } // the fingers at the last move
    | { kind: 'spent' }; // fingers still down after a pinch: ignored until all lift
  let gesture: Gesture | null = null;
  /** Fingers (or the mouse) down on the stage, in stage pixels. */
  const points = new Map<number, Point>();
  let lastTap: { t: number; p: Point } | null = null;
  let panning = $state(false);

  function onStage(e: PointerEvent | WheelEvent): Point {
    const b = box.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top };
  }

  function twoFingers(): Spread {
    const [a, b] = [...points.values()];
    return spread(a, b);
  }

  /** The two fingers down, as a collage's copies take them. */
  function pairOf(): [[number, number], [number, number]] {
    const [a, b] = [...points.values()];
    return [
      [a.x, a.y],
      [b.x, b.y],
    ];
  }

  /** Whatever one finger was doing stops: a stroke is dropped, the original hides. */
  function stopOne() {
    if (gesture?.kind === 'press' || gesture?.kind === 'wait') clearTimeout(gesture.timer);
    if (gesture?.kind === 'hold') app.compare(false);
    if (gesture?.kind === 'paint') tool?.cancel();
  }

  function down(e: PointerEvent) {
    if (!g || !shown || (e.target as HTMLElement).closest('button')) return;
    if (e.pointerType === 'mouse' && e.button !== 0 && e.button !== 1) return;
    // The first finger of a new touch (or the mouse): no other pointer can
    // be down, so any still listed lost their lift on the way (a lift
    // outside the page, a browser gesture). Left in, a stale finger would
    // turn every later touch into a pinch against it. (Found and fixed in
    // photoRx 0.10.0, whose stage is this one.)
    if (e.isPrimary && points.size) {
      stopOne();
      points.clear();
      gesture = null;
      panning = false;
    }
    box.setPointerCapture(e.pointerId);
    const p = onStage(e);
    points.set(e.pointerId, p);
    if (points.size === 2) {
      stopOne();
      gesture = copies?.pair(...pairOf()) ? { kind: 'pair' } : { kind: 'pinch', last: twoFingers() };
      return;
    }
    if (points.size > 2) return;
    if (e.button === 1) {
      e.preventDefault(); // no autoscroll
      gesture = { kind: 'pan', last: p };
      panning = true;
    } else if (app.maskTarget && painter && !app.tool.show) {
      // The mask is hidden to look at the picture, so a finger held still
      // shows the original, as anywhere else. Moving or lifting paints.
      const timer = window.setTimeout(() => {
        if (gesture?.kind !== 'wait') return;
        gesture = { kind: 'hold' };
        app.compare(true);
      }, PAINT_HOLD_MS);
      gesture = { kind: 'wait', start: p, timer, e };
    } else if (copies?.down(e) || words?.down(e)) {
      gesture = { kind: 'paint' };
    } else if (drawing && !app.placing) {
      gesture = painter ? { kind: 'paint' } : { kind: 'spent' };
      painter?.down(e);
    } else {
      const timer = window.setTimeout(() => {
        if (gesture?.kind !== 'press') return;
        gesture = { kind: 'hold' };
        app.compare(true);
      }, HOLD_MS);
      gesture = { kind: 'press', start: p, timer };
    }
  }

  function move(e: PointerEvent) {
    const p = onStage(e);
    if (!points.has(e.pointerId)) {
      // The mouse moving with no button down: the brush outline, the cursor.
      if (drawing) tool?.move(e);
      return;
    }
    points.set(e.pointerId, p);
    if (!gesture || !g) return;
    switch (gesture.kind) {
      case 'pair':
        if (points.size >= 2) copies?.pairMove(...pairOf());
        break;
      case 'pinch':
        // Step by step from the last move, not from where the pinch began:
        // past the zoom's limits a pinch reverses at once instead of
        // waiting for the fingers to come back, and a stage resized
        // meanwhile cannot make the picture jump.
        if (points.size >= 2) {
          const now = twoFingers();
          app.setView(pinch(app.view, gesture.last, now, g));
          gesture = { kind: 'pinch', last: now };
        }
        break;
      case 'wait':
        if (Math.hypot(p.x - gesture.start.x, p.y - gesture.start.y) <= PAINT_SLOP) break;
        clearTimeout(gesture.timer);
        painter?.down(gesture.e);
        gesture = { kind: 'paint' };
        painter?.move(e);
        break;
      case 'paint':
        tool?.move(e);
        break;
      case 'press':
        if (Math.hypot(p.x - gesture.start.x, p.y - gesture.start.y) <= SLOP) break;
        clearTimeout(gesture.timer);
        // A drag, not a tap or a hold: it pans (by the whole move so far),
        // unless at fit, where there is nothing to pan.
        if (app.zoomed) {
          panning = true;
          gesture = panBy({ kind: 'pan', last: gesture.start }, p);
        } else {
          gesture = { kind: 'spent' };
        }
        break;
      case 'pan':
        gesture = panBy(gesture, p);
        break;
    }
  }

  function panBy(pan_: { kind: 'pan'; last: Point }, p: Point): Gesture {
    if (g) app.setView(pan(app.view, p.x - pan_.last.x, p.y - pan_.last.y, g));
    return { kind: 'pan', last: p };
  }

  function up(e: PointerEvent) {
    if (!points.has(e.pointerId)) return;
    points.delete(e.pointerId);
    const was = gesture;
    if (was?.kind === 'pair') copies?.pairEnd();
    if (points.size === 0) {
      gesture = null;
      panning = false;
    } else if (was?.kind === 'pinch' || was?.kind === 'pair') {
      gesture = { kind: 'spent' }; // one finger left: wait for it to lift
    }
    // Cancelled by the browser, or the capture lost with the finger still
    // down: no tap, and a stroke is dropped.
    const cancelled = e.type !== 'pointerup';
    if (was?.kind === 'paint') {
      if (cancelled) tool?.cancel();
      else tool?.up(e);
    } else if (was?.kind === 'wait') {
      clearTimeout(was.timer);
      if (!cancelled) {
        painter?.down(was.e);
        painter?.up(e);
      }
    } else if (was?.kind === 'hold') {
      app.compare(false);
    } else if (was?.kind === 'press') {
      clearTimeout(was.timer);
      if (!cancelled) tap(onStage(e));
    }
  }

  /**
   * Two taps close together toggle the zoom about where they landed. One
   * tap alone toggles full view, but only once the second has had its
   * chance not to come, so a double tap never flashes the panels.
   */
  let singleTimer = 0;
  function tap(p: Point) {
    const now = performance.now();
    const near = lastTap && now - lastTap.t < DOUBLE_TAP_MS && Math.hypot(p.x - lastTap.p.x, p.y - lastTap.p.y) < 30;
    lastTap = near ? null : { t: now, p };
    clearTimeout(singleTimer);
    if (near) {
      app.toggleZoom(p);
    } else {
      singleTimer = window.setTimeout(() => {
        lastTap = null;
        // On a text or a shape: that is in hand. With the panels away there is no
        // card to show, so a tap brings them back first.
        if (!app.fullView && shownRect && app.pickThing([p.x - shownRect.x, p.y - shownRect.y], shownRect)) return;
        if (!drawing && !app.collage && !app.cropping) app.fullView = !app.fullView;
      }, DOUBLE_TAP_MS);
    }
  }

  function wheel(e: WheelEvent) {
    if (!g || !shown) return;
    e.preventDefault();
    // Lines and pages to pixels, roughly, for mice that report them.
    const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? box.clientHeight : 1;
    if (e.ctrlKey || e.metaKey) {
      // A trackpad pinch arrives as ctrl + wheel.
      app.setView(wheelZoom(app.view, e.deltaY * unit, onStage(e), g));
    } else if (app.zoomed) {
      app.setView(pan(app.view, -e.deltaX * unit, -e.deltaY * unit, g));
    }
  }

  let recipes: RecipePicker;

  const cursor = $derived(
    drawing && !(app.placing && paintCursor === 'default') ? paintCursor : panning ? 'grabbing' : app.zoomed ? 'grab' : 'default',
  );
</script>

<div
  class="box"
  class:full={app.fullView}
  bind:this={box}
  style:cursor
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  onpointerleave={() => tool?.leave()}
  oncontextmenu={(e) => e.preventDefault()}
  role="presentation"
>
  {#if app.standIn}
    <!-- The photo being opened, from its thumbnail (or the file itself),
         until its first render arrives: it goes soft after 200 ms, and the
         render sharpens in over it. Placed as the photo will be at fit. -->
    <img class="standin" src={app.standIn.url} alt="" draggable="false" />
  {:else if shown}
    {#if paper && g}<PaperLayer {paper} photo={rect} stage={g.box} side="under" />{/if}
    {#if ahead}
      <!-- The patch below covers the screen. -->
    {:else if app.justCropped && !(app.comparing && app.originalUrl)}
      <!-- Just cropped: the crop screen's picture, cut here. -->
      {@const s = app.justCropped}
      <div
        class="picture cut"
        style:left="{shownRect.x}px"
        style:top="{shownRect.y}px"
        style:width="{shownRect.w}px"
        style:height="{shownRect.h}px"
      >
        <img
          src={s.url}
          alt="Cropped preview"
          draggable="false"
          style:width="{s.size.w}px"
          style:height="{s.size.h}px"
          style:transform="scale({shownRect.w / s.crop.w}) translate({-s.crop.x}px, {-s.crop.y}px) {s.matrix
            ? matrix3d(s.matrix)
            : ''}"
        />
      </div>
    {:else}
      <img
        class="picture"
        class:sharpen={shown === app.sharpenUrl}
        src={shown}
        alt={app.comparing ? 'Original photo' : 'Glitched preview'}
        draggable="false"
        style:left="{shownRect.x}px"
        style:top="{shownRect.y}px"
        style:width="{shownRect.w}px"
        style:height="{shownRect.h}px"
      />
    {/if}
    {#if app.zoomed && !app.comparing && sameCanvas(app.stageSize, shownCanvas)}
      <!-- The zoom prefetch (0.11.1, as photoRx 0.17.0's): sharp pieces
           made around the view, under the patch, so a pan shows them at
           once. -->
      {#each app.pieces as piece (piece.url)}
        <img
          class="picture patch"
          class:pixelated
          src={piece.url}
          alt=""
          draggable="false"
          style:left="{rect.x + piece.rect.x * rect.w}px"
          style:top="{rect.y + piece.rect.y * rect.h}px"
          style:width="{piece.rect.w * rect.w}px"
          style:height="{piece.rect.h * rect.h}px"
        />
      {/each}
    {/if}
    {#if patch}
      <!-- Part of the full-resolution render, placed over the same part of
           the picture; it moves with a pan until the next one arrives. -->
      <img
        class="picture patch"
        class:pixelated
        class:sharpen={patch.url === freshPatch}
        src={patch.url}
        alt=""
        draggable="false"
        style:left="{shownRect.x + patch.rect.x * shownRect.w}px"
        style:top="{shownRect.y + patch.rect.y * shownRect.h}px"
        style:width="{patch.rect.w * shownRect.w}px"
        style:height="{patch.rect.h * shownRect.h}px"
      />
    {/if}
    {#if (clipping.low || clipping.high) && !app.comparing && app.imageUrl && !app.justCropped}
      <!-- The histogram's lights: what is clipped, over the picture, and
           over its sharp part from that part's own pixels. -->
      {#if !ahead}<ClipMarks src={app.imageUrl} x={shownRect.x} y={shownRect.y} w={shownRect.w} h={shownRect.h} />{/if}
      {#if patch}
        <ClipMarks
          src={patch.url}
          x={shownRect.x + patch.rect.x * shownRect.w}
          y={shownRect.y + patch.rect.y * shownRect.h}
          w={patch.rect.w * shownRect.w}
          h={patch.rect.h * shownRect.h}
        />
      {/if}
    {/if}
    {#if app.regionHint}
      <!-- The region is a share of the raster's bytes, and rows follow each
           other, so it is the same share of the height: a horizontal band. -->
      {@const r = app.regionHint}
      <div
        class="band"
        aria-hidden="true"
        style:left="{rect.x}px"
        style:top="{rect.y}px"
        style:width="{rect.w}px"
        style:height="{rect.h}px"
      >
        <div class="shade" style:top="0" style:height="{r.s}%"></div>
        <div class="edge" style:top="{r.s}%" style:height="{r.e - r.s}%"></div>
        <div class="shade" style:top="{r.e}%" style:bottom="0"></div>
      </div>
    {/if}
    {#if paper && g}<PaperLayer {paper} photo={rect} stage={g.box} side="over" faded={app.canvasFaded} />{/if}
    {#if app.cutting && g}
      <!-- Where a collage's other pieces are; the fingers are the painter's. -->
      <CollageStage host={app} rect={maskRect} visible={rect} stage={g.box} hidden={app.comparing} />
    {/if}
    {#if app.maskTarget && g}
      <!-- What is being painted, Done and compare are in the top bar:
           nothing floats over the photo while painting. -->
      <!-- The painter measures against the whole photo, which reaches past
           a crop: masks are shares of the photo (D-52). A feather stops
           at the edge of what the jams run on: the crop, or with a crop of
           the result, the whole photo. Kept, out of sight, while comparing. -->
      <MaskPainter
        bind:this={maskPainter}
        bind:cursor={paintCursor}
        host={app}
        rect={maskRect}
        canvas={app.cropsResult ? maskRect : rect}
        visible={rect}
        stage={g.box}
        hidden={app.comparing}
      />
    {:else if app.placing && g}
      <CollageStage
        bind:this={copies}
        bind:cursor={paintCursor}
        host={app}
        rect={maskRect}
        visible={rect}
        stage={g.box}
        hidden={app.comparing}
      />
    {:else if app.pullTarget && !app.comparing && g}
      <!-- Strokes are shares of the whole photo too (D-64). -->
      <PullPainter bind:this={pullPainter} bind:cursor={paintCursor} rect={maskRect} />
    {:else if app.thingStep && !app.comparing && !app.fullView && g}
      {@const step = app.thingStep}
      {#if app.heldStep?.uid === step.uid && shownRect && maskRect}<ThingLayer it={step.it} on={maskRect} clip={shownRect} stage={g.box} opacity={app.heldStep.opacity} />{/if}
      <ThingStage bind:this={words} it={step.it} rect={maskRect} onchange={(it, done) => app.setThing(step.uid, it, done)} onlift={(up) => app.holdThing(up ? step.uid : null)} ontap={([x, y]) => shownRect && app.pickThing([x - shownRect.x, y - shownRect.y], shownRect)} />
    {/if}
    {@const lg = app.lens && app.geometryOf(shownCanvas)}
    {#if lg && !ahead && !app.justCropped && !drawing && !app.collage && !app.cropping}
      <!-- Away while the fingers have other work: a finger's own magnifier
           is there for that. -->
      <Lens g={lg} src={shown} />
    {/if}
  {:else if !app.doc}
    <div class="empty">
      <p>Open a photo to start: JPEG, PNG, TIFF, BMP, or a raw (RAF, CR2, DNG).</p>
      <button class="button primary" onclick={onopen}>Open a photo</button>
      <p class="dim hint">
        {app.desktop ? 'Or drop one here.' : 'Or drop one here. Photos go to this glitchrx server only.'}
      </p>
    </div>
  {/if}

  <WorkingLine />
  <!-- The export bar (D-85): the step, a progress line along the bottom
       and an X to cancel; then, on a phone, the file ready to save; then
       how it ended, for a moment. -->
  {#if app.exportRun && !drawing}
    {@const r = app.exportRun}
    {@const known = r.stage === 'render' && r.total > 0}
    <div class="working export" role="status">
      <span class="what">{app.exportLabel()}</span>
      <button class="icon-btn flat" onclick={() => app.cancelExport()} title="Cancel" aria-label="Cancel the export">
        <XMark size={18} />
      </button>
      <span class="track" aria-hidden="true">
        <span class="fill" class:sliding={!known} style:width={known ? `${(100 * r.done) / r.total}%` : null}></span>
      </span>
    </div>
  {:else if app.ready && !drawing}
    <div class="working export" role="status">
      <span class="what">{app.ready.name} is ready</span>
      <button class="button primary save" onclick={() => app.share()} title="Save" aria-label="Save">
        <Save size={18} strokeWidth={2} />
      </button>
      <button class="icon danger" onclick={() => (app.ready = null)} title="Discard" aria-label="Discard">
        <Trash2 size={18} strokeWidth={1.75} />
      </button>
    </div>
  {:else if app.exportNote && !drawing}
    <div class="working export" role="status">
      <Check size={16} strokeWidth={2} />
      <span class="what">{app.exportNote}</span>
    </div>
  {:else if app.working && !drawing}
    <div class="working" role="status">{app.working}</div>
  {:else if app.heavy}
    <div class="working heavy" role="status">
      {app.heavy}.
      <button class="button" onclick={() => app.render('exact')}>Try exact</button>
    </div>
  {/if}

  {#if app.continueFrom.length && app.doc && !app.cropping && !drawing && !app.working && !app.fullView}
    <!-- Picking up an old edit (5e): this photo has recipes saved on the
         server. The newest is one tap away; More lists them all. -->
    {@const r = app.continueFrom[0]}
    <div class="continue glass" role="status">
      <span class="ct">
        Continue from <span class="rname">{recipeTitle(r.name)}</span>
        <span class="dim">{ago(r.modified)}</span>
      </span>
      {#if app.continueFrom.length > 1}
        <button class="plain" onclick={() => recipes.open()}>More</button>
      {/if}
      <button class="button primary go" onclick={() => app.loadSaved(r)}>Continue</button>
      <button class="icon-btn flat" onclick={() => (app.continueFrom = [])} aria-label="Not now" title="Not now">
        <XMark size={18} />
      </button>
    </div>
  {/if}
  {#if app.cropping && app.doc}
    <CropScreen host={app} />
  {/if}
</div>

<RecipePicker bind:this={recipes} />

<style>
  .continue {
    position: absolute;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    width: max-content;
    max-width: calc(100% - 24px);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 4px 4px 14px;
    border-radius: 999px;
    --under: var(--card); /* the glass is the cards' color */
    background: var(--glass);
    backdrop-filter: saturate(180%) blur(16px);
    box-shadow: var(--shadow);
    z-index: 2;
    font-size: 0.9rem;
  }

  .ct {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rname {
    font-weight: 600;
  }

  .continue .go {
    min-height: 34px;
    padding: 4px 14px;
    border-radius: 999px;
  }

  /* The stage less what lies under the phone's bottom sheet (App sets
     --under-sheet): the view's edges, and so how far a zoomed picture can
     pan, are where the photo is still visible. */
  .box {
    position: absolute;
    inset: 0 0 calc(var(--under-sheet, 0px) + var(--strip, 0px));
    display: flex;
    align-items: center;
    justify-content: center;
    /* The stage clips (App.svelte), so a zoomed photo shows behind the
       phone sheet's rounded corners. */
    /* The stage handles pinch and pan itself. */
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
  }

  /* Placed by the view; may be far larger than the stage when zoomed. */
  .picture {
    position: absolute;
    max-width: none;
    display: block;
    pointer-events: none;
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
  }

  .cut {
    overflow: hidden;
  }

  .cut img {
    position: absolute;
    left: 0;
    top: 0;
    max-width: none;
    transform-origin: 0 0;
  }

  .patch.pixelated {
    image-rendering: pixelated;
  }

  .empty {
    text-align: center;
    padding: var(--pad);
    color: var(--stage-fg);
  }

  .empty .dim {
    color: color-mix(in srgb, var(--stage-fg) 70%, var(--stage));
  }

  .hint {
    font-size: 0.9em;
    max-width: 32ch;
    margin-inline: auto;
  }

  /* Sharpen-in (from photoRx 0.14.0, D-80). The stand-in fills the stage
     as the photo will at fit, and goes slightly soft after 200 ms (a CSS
     delay), so a quick open never blurs; the render that follows comes
     into focus. With reduced motion: soft while waiting, sharp at once. */
  .standin {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
    user-select: none;
    animation: soften 0.3s ease-out 0.2s both;
  }

  @keyframes soften {
    from {
      filter: blur(0);
    }
    to {
      filter: blur(3px);
    }
  }

  .picture.sharpen {
    animation: sharpen 0.35s ease-out both;
  }

  @keyframes sharpen {
    from {
      filter: blur(3px);
    }
    to {
      filter: blur(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .standin {
      animation: none;
      filter: blur(3px);
    }

    .picture.sharpen {
      animation: none;
    }
  }

  /* Floating "glass" elements over the photo: blurred, rounded pills. */
  .working {
    --under: var(--card); /* the glass is the cards' color */
    background: var(--glass);
    backdrop-filter: saturate(180%) blur(16px);
    box-shadow: var(--shadow);
    border-radius: 999px;
    position: absolute;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    padding: 6px 14px;
    font-size: 0.9rem;
    white-space: nowrap;
  }

  /* The export bar (D-85): room for its buttons, the text giving way
     first, and a thin progress line inside the bottom edge. */
  .working.export {
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: calc(100% - 24px);
    padding: 3px 4px 5px 14px;
  }

  .export .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-variant-numeric: tabular-nums;
  }

  .export :global(svg) {
    flex: none;
  }

  .export > :global(svg) {
    color: var(--accent);
  }

  .export button {
    flex: none;
    min-height: 32px;
    min-width: 32px;
    padding: 0 6px;
  }

  .export .save {
    border-radius: 999px;
    padding: 0 10px;
  }

  .track {
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: 3px;
    height: 2px;
    border-radius: 1px;
    overflow: hidden;
    background: var(--fill);
  }

  .fill {
    display: block;
    height: 100%;
    width: 0;
    background: var(--accent);
    transition: width 0.25s linear;
  }

  /* Encoding (or before the first answer): no telling how long. A soft
     band sweeps across, easing in and out, and leaves the track entirely
     before the next pass starts (Phil, 2026-11-27: the short hard bar
     looped too fast, and looked reset before it reached the end). */
  .fill.sliding {
    width: 45%;
    transition: none;
    border-radius: 1px;
    background: linear-gradient(90deg, transparent, var(--accent) 30%, var(--accent) 70%, transparent);
    animation: sweep 1.6s cubic-bezier(0.45, 0, 0.55, 1) infinite;
  }

  /* From just off the left to just off the right: the band is 45% of the
     track, so 100 / 45 of its own width carries it clear. */
  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(223%);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .fill.sliding {
      animation: none;
      width: 100%;
      opacity: 0.6;
    }
  }

  /* Full view reaches the screen's top edge: keep clear of the notch. */
  .full .working {
    top: max(12px, env(safe-area-inset-top));
  }

  /* Region band: shade outside it, thin accent edges along it. */
  .band {
    position: absolute;
    pointer-events: none;
  }

  .shade {
    position: absolute;
    left: 0;
    right: 0;
    background: rgb(0 0 0 / 0.5);
  }

  .edge {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 2px solid var(--accent);
    border-bottom: 2px solid var(--accent);
  }

  .heavy {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 4px 4px 14px;
    max-width: calc(100% - 24px);
    white-space: normal;
    color: var(--warn);
  }

  .heavy button {
    border-radius: 999px;
    min-height: 30px;
    flex: none;
  }
</style>
