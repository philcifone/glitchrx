<script lang="ts">
  // Layout shell: top bar, preview stage, step stack, status bar.
  // Desktop: stage centre, stack on the right. Phone: stage on top, the
  // stack as a bottom sheet that can be expanded.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { storageGet, storageSet } from './lib/storage';
  import Histogram from './components/Histogram.svelte';
  import { noClipping } from './lib/clipping.svelte';
  import { onMount, tick } from 'svelte';
  import { sineInOut } from 'svelte/easing';
  import { MediaQuery } from 'svelte/reactivity';
  import { app } from './lib/app.svelte';
  import { applySavedTheme } from './lib/theme';
  import TopBar from './components/TopBar.svelte';
  import Preview from './components/Preview.svelte';
  import StepStack from './components/StepStack.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import Readout from './components/Readout.svelte';
  import { edgeTab } from './lib/edgetab.svelte';
  import OpenDialog from './components/OpenDialog.svelte';
  import ExportDialog from './components/ExportDialog.svelte';
  import PresetsDialog from './components/PresetsDialog.svelte';
  import UnsavedDialog from './components/UnsavedDialog.svelte';
  import TakenDialog from './components/TakenDialog.svelte';
  import SaveViewer from './components/SaveViewer.svelte';
  import SavedNotice from './components/SavedNotice.svelte';
  import SettingsDialog from './components/SettingsDialog.svelte';
  import Handle from 'rx-ui/Handle.svelte';
  import MaskScreen from 'rx-ui/MaskScreen.svelte';
  import { JAM } from './lib/words';
  import { removeCopy } from 'rx-ui/collage';
  import type { Place } from 'rx-ui/pane';
  import { CLOSE_BELOW, FIRST_ABOVE, limits, savedShare, saveShare, shareOf } from './lib/barheight';
  import { stepSize } from './lib/pull';
  import { clampWidth, DEFAULT_WIDTH, MAX_WIDTH, MIN_WIDTH, saveWidth, savedWidth } from './lib/panelwidth';

  let openDialog: OpenDialog;

  /** The system's Open dialog in the desktop app, ours in a browser. */
  async function open() {
    if (app.desktop) void app.openNative();
    else if (await app.mayReplace()) openDialog.show();
  }
  let exportDialog: ExportDialog;
  // Save, in the question about unsaved work.
  $effect(() => {
    if (!app.wantExport) return;
    app.wantExport = false;
    void exportDialog.show();
  });
  let presetsDialog: PresetsDialog;
  let settingsDialog: SettingsDialog;
  let sheetExpanded = $state(false);

  /**
   * The photo fills the screen: in full view (not while masking or
   * pulling, which need the bars), and always while cropping, as Photos
   * does, so the frame has room on a phone (Phil, 2026-11-25). The crop
   * bar has its own Cancel and Crop; leaving puts the layout back.
   */
  const full = $derived(!!app.cropping || (app.fullView && !app.drawing && !app.collage));
  /** A mask has a screen in the jams' place; a collage's pieces are cut in
   *  its card. */
  const maskScreen = $derived(!!app.maskTarget && !app.collage);

  // The status bar's own height, so the layout can animate it away in
  // full view: grid rows animate between lengths, not from `auto`. The top
  // bar's row has a set height (--top-h below), as the bar itself is fixed.
  let statusH = $state(0);

  // The panel on a phone follows the finger, and the photo grows or shrinks
  // with it; let go, it settles expanded, normal, or down to just its
  // grabber (full view). The grabber and its rules are rx-ui's Handle; the
  // rows it moves are written here.
  let stageEl = $state<HTMLElement>();
  let sheetEl = $state<HTMLElement>();
  /** The stage's share while a finger drags the panel. */
  let dragShare = $state<number | null>(null);

  // Below this the panel is a sheet, as in the styles.
  const narrow = matchMedia('(max-width: 760px)');
  let phone = $state(narrow.matches);

  // The histogram of the finished picture, as photoRx's editor has it: under
  // the photo on a phone, on top of the panel on a desktop, where it folds.
  const HISTOGRAM_KEY = 'glitchrx.histogramHidden';
  let histogramHidden = $state(storageGet(HISTOGRAM_KEY) === '1');
  function toggleHistogram() {
    histogramHidden = !histogramHidden;
    storageSet(HISTOGRAM_KEY, histogramHidden ? '1' : '0');
  }
  const histogramOf = $derived(app.imageUrl ?? '');
  const histogramUnder = $derived(phone && !!histogramOf && !full && !app.cropping);
  // Its lights' marks go with it: there would be no way to turn them off.
  $effect(() => {
    if (!histogramUnder && (phone || histogramHidden)) noClipping();
  });
  $effect(() => {
    const on = () => (phone = narrow.matches);
    narrow.addEventListener('change', on);
    return () => narrow.removeEventListener('change', on);
  });

  const place = $derived<Place>(full ? 'down' : sheetExpanded ? 'expanded' : 'normal');

  function goTo(p: Place) {
    if (p === 'down') {
      app.fullView = true;
      return;
    }
    app.fullView = false;
    sheetExpanded = p === 'expanded';
  }

  /** Rows while dragging; otherwise the classes below decide. The place is
   *  still where the drag began, so the bars stay away on the way out of
   *  full view. */
  const dragRows = $derived.by(() => {
    if (dragShare === null) return undefined;
    const [top, status] = place === 'down' ? ['0px', '0px'] : ['var(--top-h, auto)', 'var(--status-h, auto)'];
    return `${top} minmax(0, ${dragShare}fr) minmax(var(--peek), ${100 - dragShare}fr) ${status}`;
  });

  // RX-UI: the bottom bar opening as a drawer, copied from photoRx's editor.
  //
  // It opens (its chevron, a tap on it, or I) to what the last render did,
  // over the lower part of the jams' room (photoRx's takes all of it), so
  // the jams above can be worked while their times show. On a desktop it is
  // as wide as the window, and the photo moves up to stay whole over it; a
  // phone's photo is above the jams, and stays put.
  const calm = new MediaQuery('prefers-reduced-motion: reduce');
  let barOpen = $state(false);
  let drawerEl = $state<HTMLElement>();
  let footEl = $state<HTMLElement>();
  let drawerH = $state(0);

  // Its height is the user's: the line is dragged up or down, or the arrow
  // keys move it from the grip. Kept on this device, as a share of the
  // room, for a phone and a desktop apart.
  // Until then a phone's leaves the add tab's plus in reach (null).
  let shares = $state<{ phone: number | null; desktop: number | null }>({ phone: savedShare(true), desktop: savedShare(false) });
  const share = $derived(phone ? shares.phone : shares.desktop);
  let sizing = $state<{ y: number; h: number; moved: boolean; want: number; was: number | null } | null>(null);

  /** How far the opened bar stands over the closed one. */
  const barLift = $derived(barOpen ? Math.max(0, drawerH - statusH) : 0);
  $effect(() => {
    edgeTab.covered = barLift;
  });

  /** The room it may take: the jams' panel and the bar's own row. */
  function barRoom(): number {
    if (!sheetEl || !footEl) return 0;
    // A phone's panel laps over the photo by its rounded corners.
    const lap = parseFloat(getComputedStyle(sheetEl).marginTop) || 0;
    return footEl.getBoundingClientRect().bottom - sheetEl.getBoundingClientRect().top + lap;
  }

  function setBar(h: number) {
    shares[phone ? 'phone' : 'desktop'] = shareOf(h, barRoom(), phone);
  }

  function keepBar() {
    if (share !== null) saveShare(share, phone);
  }

  function sizeDown(e: PointerEvent) {
    if (e.button !== 0 || !e.isPrimary || (e.target as HTMLElement).closest('.dismiss')) return;
    sizing = { y: e.clientY, h: drawerH, moved: false, want: drawerH, was: share };
  }

  // Heard on the whole window: a quick mouse is off the thin line at once,
  // and capturing the pointer would take the chevron's clicks.
  function sizeMove(e: PointerEvent) {
    if (!sizing) return;
    const by = sizing.y - e.clientY;
    // A few pixels are still a tap, which closes it.
    if (!sizing.moved) {
      if (Math.abs(by) < 5) return;
      sizing.moved = true;
    }
    sizing.want = sizing.h + by;
    setBar(sizing.want);
  }

  function sizeUp(e: PointerEvent) {
    const s = sizing;
    sizing = null;
    if (!s?.moved) return;
    // The click that follows a drag is not a tap on the bar.
    const stop = (c: Event) => c.stopPropagation();
    window.addEventListener('click', stop, { capture: true, once: true });
    setTimeout(() => window.removeEventListener('click', stop, { capture: true }));
    if (s.want < statusH + CLOSE_BELOW && e.type === 'pointerup') {
      // Dragged all the way down: closed, to open next time as it was.
      shares[phone ? 'phone' : 'desktop'] = s.was;
      toggleBar();
    } else keepBar();
  }

  function sizeKey(e: KeyboardEvent) {
    const step = e.shiftKey ? 96 : 24;
    if (e.key === 'ArrowUp') setBar(drawerH + step);
    else if (e.key === 'ArrowDown') setBar(drawerH - step);
    else return;
    e.preventDefault();
    e.stopPropagation();
    keepBar();
  }

  function toggleBar() {
    if (edgeTab.open || app.cropping) return; // the add tab's palette is up
    // It takes the jams' room, which full view gives to the photo.
    if (!barOpen) app.fullView = false;
    const held = document.activeElement?.closest('.opener');
    barOpen = !barOpen;
    // The chevron rides on the drawer: the keyboard's focus goes along.
    if (held) void tick().then(() => (barOpen ? drawerEl : footEl)?.querySelector<HTMLElement>('.opener')?.focus());
  }

  /** The drawer starts with its line exactly on the closed bar's, and rises
   *  by the rest of its height. `--lift` (0 to 1) flips the chevron along
   *  the way. */
  function drawer(_: Element) {
    return {
      // A desktop's has about twice as far to go.
      duration: calm.current ? 0 : phone ? 300 : 375,
      easing: sineInOut,
      css: (t: number, u: number) => `transform: translateY(calc((100% - ${statusH}px) * ${u})); --lift: ${t}`,
    };
  }

  // The photo filling the screen (full view, cropping) closes it.
  $effect(() => {
    if (full) barOpen = false;
  });

  /** I opens and closes the bar, and Escape closes it, before Escape's
   *  other uses: it lies over them. True when the key was for it. */
  function barKey(e: KeyboardEvent): boolean {
    if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return false;
    const i = e.key.toLowerCase() === 'i';
    if (!i && !(e.key === 'Escape' && barOpen)) return false;
    // A dialog on top has the keys, and so does the add tab's palette.
    if (edgeTab.open || document.querySelector('dialog[open]')) return false;
    toggleBar();
    return true;
  }

  onMount(() => {
    applySavedTheme();
    void app.init();
  });

  /** Undo/redo shortcuts, except while typing in a field. */
  function onKey(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if (el.closest('input[type="text"], input[type="number"], textarea, select')) return;
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === 'Escape' && app.lens && !app.drawing && !app.collage && !el.closest('dialog')) {
      e.preventDefault();
      app.closeLens();
    } else if (barKey(e)) {
      e.preventDefault();
    } else if (mod && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) app.redo();
      else app.undo();
    } else if (mod && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      app.redo();
    } else if (e.key === '\\' && !e.repeat) {
      app.compare(true);
    } else if (!mod && !e.altKey && e.key.toLowerCase() === 'z' && app.doc) {
      e.preventDefault();
      app.toggleZoom(); // fit to 100% and back, as in Lightroom
    } else if (app.pullTarget && !mod && !e.altKey) {
      pullKey(e);
    } else if (app.masking && !mod && !e.altKey) {
      maskKey(e);
    } else if (app.collage && !mod && !e.altKey) {
      collageKey(e);
    } else if (e.key === 'Escape' && app.fullView) {
      app.fullView = false;
    }
  }

  /**
   * Mask editing shortcuts, Photoshop style: B and E paint and erase with
   * a brush (the active one, else the last, else a new one), [ and ] size
   * it, Enter or Esc finish (a pen path being drawn first, then editing),
   * Delete removes the picked pen point.
   */
  function maskKey(e: KeyboardEvent) {
    const uid = app.masking!;
    const k = e.key.toLowerCase();
    if (k === 'b' || k === 'e') {
      const ops = app.maskTarget?.mask?.op ?? [];
      if (app.activeOp === null || ops[app.activeOp]?.shape !== 'brush') {
        let last = ops.length - 1;
        while (last >= 0 && ops[last].shape !== 'brush') last--;
        if (last >= 0) app.selectComponent(uid, last);
        else app.addComponent(uid, 'brush');
      }
      app.setTool({ tool: k === 'e' ? 'erase' : 'paint' });
    } else if (e.key === '[') app.setTool({ size: Math.max(0.005, Math.round(app.tool.size * 0.85 * 10000) / 10000) });
    else if (e.key === ']') app.setTool({ size: Math.min(0.3, Math.round(app.tool.size * 1.18 * 10000) / 10000) });
    else if ((e.key === 'Escape' || e.key === 'Enter') && app.penPlacing) app.finishPen();
    else if (e.key === 'Escape' || e.key === 'Enter') app.stopMasking();
    else if ((e.key === 'Delete' || e.key === 'Backspace') && app.penPoint !== null) app.removePenPoint();
    else return;
    e.preventDefault();
  }

  /** A collage: Enter or Esc finish, and Delete
   *  removes the copy in hand. */
  function collageKey(e: KeyboardEvent) {
    const onButton = !!(e.target as HTMLElement).closest('button');
    if ((e.key === 'Delete' || e.key === 'Backspace') && app.placing) removeCopy(app);
    else if (e.key === 'Escape' || (e.key === 'Enter' && !onButton)) app.stopCollage();
    else return;
    e.preventDefault();
  }

  /**
   * Pull mode: [ and ] size the selected brush or pin (or the next one),
   * Delete removes it, Enter or Esc finish.
   */
  function pullKey(e: KeyboardEvent) {
    const now = app.selectedBrush?.first.size ?? app.selectedPin?.pin.size ?? app.pullTool.size;
    if (e.key === '[' || e.key === ']') app.adjustPull({ size: stepSize(now, e.key === '[' ? -1 : 1) }, true);
    else if ((e.key === 'Delete' || e.key === 'Backspace') && (app.selectedBrush || app.selectedPin)) app.deleteSelected();
    else if (e.key === 'Escape' || e.key === 'Enter') app.stopPulling();
    else return;
    e.preventDefault();
  }

  function onKeyUp(e: KeyboardEvent) {
    if (e.key === '\\') app.compare(false);
  }

  // Drop a photo anywhere to open it (desktop).
  let dragging = $state(false);
  async function onDrop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    const file = e.dataTransfer?.files[0];
    if (file && (await app.mayReplace())) void app.openFile(file);
  }

  // The jam panel's width on a desktop: drag its left edge (or use the
  // arrow keys on it), double-click to reset (Phil, 2026-12-07).
  let panelW = $state(clampWidth(savedWidth(), innerWidth));
  let resizing = $state<{ x: number; w: number } | null>(null);

  function setPanel(w: number) {
    panelW = clampWidth(w, innerWidth);
  }

  function resizeDown(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    resizing = { x: e.clientX, w: panelW };
  }

  function resizeMove(e: PointerEvent) {
    // Dragging left widens the panel.
    if (resizing) setPanel(resizing.w + resizing.x - e.clientX);
  }

  function resizeUp() {
    if (!resizing) return;
    resizing = null;
    saveWidth(panelW);
  }

  function resizeKey(e: KeyboardEvent) {
    const step = e.shiftKey ? 64 : 16;
    if (e.key === 'ArrowLeft') setPanel(panelW + step);
    else if (e.key === 'ArrowRight') setPanel(panelW - step);
    else if (e.key === 'Home') setPanel(DEFAULT_WIDTH);
    else return;
    e.preventDefault();
    saveWidth(panelW);
  }
</script>

<!-- A smaller window keeps the panel inside its limits. -->
<svelte:window
  onkeydown={onKey}
  onkeyup={onKeyUp}
  onresize={() => setPanel(panelW)}
  onpointermove={sizeMove}
  onpointerup={sizeUp}
  onpointercancel={sizeUp}
/>

<div
  class="app"
  class:expanded={sheetExpanded}
  class:full
  class:cropping={!!app.cropping}
  class:grabbing={dragShare !== null || resizing !== null || !!sizing?.moved}
  style:--panel-w={`${panelW}px`}
  style:--status-h={statusH ? `${statusH}px` : undefined}
  style:grid-template-rows={dragRows}
  class:dragging
  role="application"
  ondragover={(e) => {
    e.preventDefault();
    dragging = true;
  }}
  ondragleave={(e) => {
    if (e.target === e.currentTarget) dragging = false;
  }}
  ondrop={onDrop}
>
  <!-- The bars sit in clipping wrappers, so their rows can shrink to
       nothing and slide them off the screen. -->
  <div class="bar top" class:shown={!full}>
    <div class="bar-in">
      <TopBar onopen={open} onexport={() => exportDialog.show()} onpresets={() => presetsDialog.show()} onsettings={() => settingsDialog.show()} />
    </div>
  </div>
  <main class="stage" class:strip={histogramUnder} class:sizing={sizing?.moved} bind:this={stageEl} style:margin-bottom={!phone && barLift ? `${barLift}px` : undefined}>
    <Preview onopen={open} />
    {#if histogramUnder}<div class="under-photo"><Histogram src={histogramOf} /></div>{/if}
  </main>
  <aside class="sheet one-pane" bind:this={sheetEl} aria-label="Jams">
    <!-- Desktops: drag to make the panel wider or narrower. A focusable
         separator with a value is ARIA's resizable splitter, which the
         checker does not count as interactive. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="resizer"
      class:on={resizing !== null}
      role="separator"
      aria-orientation="vertical"
      aria-label="Panel width"
      aria-valuenow={panelW}
      aria-valuemin={MIN_WIDTH}
      aria-valuemax={MAX_WIDTH}
      tabindex="0"
      title="Drag to resize; double-click to reset"
      onpointerdown={resizeDown}
      onpointermove={resizeMove}
      onpointerup={resizeUp}
      onpointercancel={resizeUp}
      ondblclick={() => {
        setPanel(DEFAULT_WIDTH);
        saveWidth(panelW);
      }}
      onkeydown={resizeKey}
    ></div>
    <!-- Phones: the panel's grabber (hidden on wider screens). -->
    <div class="grabber">
      <Handle
        {place}
        onplace={goTo}
        ondrag={(share) => (dragShare = share)}
        picture={stageEl}
        pane={sheetEl}
        labels={{ down: maskScreen ? 'Show the mask' : 'Show the jam panel', expanded: 'Shrink the jam panel', normal: 'Expand the jam panel' }}
      />
    </div>
    <!-- Fades while the panel is down to its grabber. -->
    <!-- Shorter by the opened bottom bar, so the list scrolls to its last
         jam. The add tab stays put, and the bar slides over it. -->
    <div class="sheet-body" class:sizing={sizing?.moved} style:padding-bottom={barLift ? `${barLift}px` : undefined}>
      {#if !phone && histogramOf}
        <div class={['histogram-top', { away: histogramHidden }]}>
          {#if !histogramHidden}<div class="graph"><Histogram src={histogramOf} /></div>{/if}
          <button
            class="fold bare"
            onclick={toggleHistogram}
            aria-expanded={!histogramHidden}
            aria-label={histogramHidden ? 'Show the histogram' : 'Hide the histogram'}
            title={histogramHidden ? 'Show the histogram' : 'Hide the histogram'}
          >
            <ChevronDown size={14} strokeWidth={1.75} />
          </button>
        </div>
      {/if}
      <!-- A mask is worked on in the jams' place. They are kept meanwhile,
           so the list comes back scrolled as it was. -->
      {#if maskScreen}<MaskScreen host={app} sheet={phone} words={JAM} />{/if}
      <div class="jams" class:away={maskScreen}>
        <StepStack />
      </div>
    </div>
  </aside>
  {#if barOpen}
    <!-- The bottom bar, opened: a drawer whose front is the bar's own line. -->
    <section class="drawer" id="last-render" aria-label="The last render" bind:this={drawerEl} transition:drawer bind:offsetHeight={drawerH}
      style:height={share === null ? `${statusH + FIRST_ABOVE}px` : `${100 * share}%`} style:min-height={`${limits(0, phone).min}px`} style:max-height={`calc(100% - ${limits(0, phone).above}px)`}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="front"
        class:held={sizing?.moved}
        title="Drag to make this taller or shorter"
        onpointerdown={sizeDown}
        onmousedown={(e) => e.preventDefault() /* or Safari may start a drag of its own, and this one stops */}
      >
        <!-- A focusable separator with a value is ARIA's resizable splitter. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class="grip"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Height of the last render's panel"
          aria-valuenow={Math.round(100 * (share ?? drawerH / (barRoom() || drawerH || 1)))}
          aria-valuemin={0}
          aria-valuemax={100}
          tabindex="0"
          onkeydown={sizeKey}
        ></div>
        <StatusBar open ontoggle={toggleBar} {phone} />
      </div>
      <div class="inside"><Readout /></div>
    </section>
  {/if}
  <!-- The opened bar covers this one. -->
  <footer class="bar status" inert={barOpen} bind:this={footEl}>
    <div class="bar-in" bind:offsetHeight={statusH}>
      <StatusBar open={barOpen} ontoggle={toggleBar} {phone} />
    </div>
  </footer>
</div>

<OpenDialog bind:this={openDialog} />
<ExportDialog bind:this={exportDialog} />
<SaveViewer />
<SavedNotice />
<PresetsDialog bind:this={presetsDialog} />
<TakenDialog />
<UnsavedDialog />
<SettingsDialog bind:this={settingsDialog} />

<style>
  /* The layout is one grid whose rows (and, on a desktop, the panel's
     column) animate between places: the bars' rows between their height
     and 0, the stage and panel between shares of what is left, in fr out
     of 100. Rows interpolate only when every track has the same kind of
     size on both sides, which is why the bars are measured rather than
     left at auto. */
  .app {
    --ease: cubic-bezier(0.32, 0.72, 0, 1); /* an iOS sheet's settle */
    /* The top bar's row: TopBar's --bar-h and, in a home-screen app, the
       status bar's height. The bar itself is fixed (TopBar.svelte); the
       row holds its place, empty, so nothing below it moves. */
    --top-h: calc(44px + env(safe-area-inset-top));
    display: grid;
    height: 100dvh;
    /* The photo and the jam panel, with the add tab on the panel's right
       edge (EdgeTab; the effect rail's column is cut, Phil, 2026-12-19). */
    grid-template-columns: minmax(0, 1fr) var(--panel-w, 380px);
    grid-template-rows: var(--top-h, auto) minmax(0, 1fr) var(--status-h, auto);
    grid-template-areas:
      'top top'
      'stage sheet'
      'status status';
    transition:
      grid-template-rows 0.38s var(--ease),
      grid-template-columns 0.38s var(--ease);
  }

  /* The finger leads while dragging. */
  .app.grabbing {
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .app {
      transition: none;
    }
  }

  .app.dragging {
    outline: 3px dashed var(--accent);
    outline-offset: -6px;
  }

  .bar {
    overflow: hidden;
    min-height: 0;
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
  }

  /* While the top bar shows, its tabs may hang below it, over the photo
     (TopBar.svelte); it clips again as it slides away. */
  .bar.top.shown {
    overflow: visible;
  }

  /* Full view: the fixed bar slides up off the screen as its row shrinks
     (it is not clipped by the row, being fixed), tabs and all. */
  .bar.top :global(header) {
    transition: transform 0.38s var(--ease);
  }

  .bar.top:not(.shown) :global(header) {
    transform: translateY(calc(-100% - 16px));
  }

  @media (prefers-reduced-motion: reduce) {
    .bar.top :global(header) {
      transition: none;
    }
  }

  .bar.top {
    grid-area: top;
    /* Above the stage and the jam panel: the tabs hang 4 px below the
       bar, over them. */
    z-index: 6;
    /* Shrinking slides it up, off the top. */
    justify-content: flex-end;
  }

  .bar.status {
    grid-area: status;
    --under: var(--card);
    background: var(--bar);
  }

  /* The opened bar: as wide as the window, over the bar's own row and the
     lower part of what is above it, in the bar's surface with square
     corners, so it does not read as the jams' panel.
     The window's foot hides what has not risen yet. */
  .drawer {
    --lift: 1;
    --under: var(--card);
    grid-row: sheet-start / status-end;
    grid-column: 1 / -1;
    align-self: end;
    z-index: 51; /* the add tab is 50 */
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: linear-gradient(var(--bar), var(--bar)) var(--bg);
    will-change: transform;
  }

  .front {
    --line-foot: 6px;
    flex: none;
    position: relative;
    cursor: row-resize;
    touch-action: none; /* a finger moves the bar, not the page */
    user-select: none;
    -webkit-user-select: none;
  }

  /* In the line's own empty top edge, so it takes no room. */
  .grip {
    position: absolute;
    top: 3px;
    left: calc(50% - 16px);
    width: 32px;
    height: 3px;
    border-radius: 2px;
    background: var(--fg-dim);
    opacity: 0.45;
    transition: opacity 0.15s ease;
  }
  .held .grip,
  .grip:focus-visible {
    background: var(--accent);
    opacity: 1;
  }
  @media (hover: hover) {
    .front:hover .grip {
      opacity: 1;
    }
  }

  .inside {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 12px var(--pad) calc(12px + env(safe-area-inset-bottom));
    border-top: var(--hairline);
    font-size: 0.86rem;
    font-variant-numeric: tabular-nums;
  }

  .bar-in {
    flex: none;
  }

  .stage {
    grid-area: stage;
    min-height: 0;
    --under: var(--stage);
    background: var(--stage);
    position: relative;
    /* Clipped here, not at the preview's own edge: on a phone the preview
       ends where the sheet begins, and a zoomed photo runs on behind the
       sheet's rounded corners. */
    overflow: hidden;
    /* The photo makes room for the opened bar as the jams do (.sheet-body). */
    transition: margin-bottom 0.375s cubic-bezier(0.37, 0, 0.63, 1);
  }

  /* Dragged taller or shorter, the bar leads. */
  .stage.sizing,
  .sheet-body.sizing {
    transition: none;
  }

  /* The top bar's shadow falls on the stage, under the photo: photos are
     never shaded. (The bar draws none of its own.) It leaves with the bar. */
  .stage::before,
  .sheet::before {
    content: '';
    position: absolute;
    inset: auto 0 100%;
    height: 44px;
    box-shadow: var(--cast);
    pointer-events: none;
    transition: opacity 0.25s var(--ease);
  }

  /* The panel's is over what it holds. */
  .sheet::before {
    z-index: 3;
  }

  .app.full :is(.stage, .sheet)::before {
    opacity: 0;
  }

  .sheet {
    position: relative;
    grid-area: sheet;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
    border-left: var(--hairline);
    /* Its color is .one-pane's (rx-ui's depth.css). */
    display: flex;
    flex-direction: column;
  }

  /* Phones: the histogram, between the photo and the sheet, as photoRx's. */
  .stage.strip {
    --strip: 44px;
  }
  .under-photo {
    position: absolute;
    inset: auto 16px var(--under-sheet, 0px);
    height: 40px;
    color: var(--stage-fg);
    --histogram-gray: color-mix(in srgb, var(--stage-fg) 45%, var(--stage));
    --histogram-strength: 0.72;
  }

  /* Desktops: on top of the panel, cut into it, its handle under it. */
  .histogram-top {
    flex: none;
    padding: 12px 16px 0;
  }
  .graph {
    height: 88px;
    border-radius: var(--radius);
    overflow: hidden;
    background: color-mix(in srgb, var(--track) var(--track-ink), transparent);
    box-shadow: var(--field);
  }
  .histogram-top .fold {
    display: grid;
    place-items: center;
    width: 44px;
    height: 16px;
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    margin: 0 auto -6px;
    position: relative; /* over the jams' shade */
    z-index: 3;
    color: var(--fg-dim);
  }
  .fold :global(svg) {
    rotate: 180deg;
    transition: rotate 0.2s ease;
  }
  .fold:hover {
    color: var(--fg);
  }
  .histogram-top.away {
    padding-top: 0;
  }
  .histogram-top.away .fold {
    margin-bottom: -10px;
  }
  .away .fold :global(svg) {
    rotate: 0deg;
  }

  .grabber {
    display: none;
  }

  /* The panel's left edge: a wide grab area over the hairline, a green
     line while held or focused. */
  .resizer {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 7px;
    z-index: 5;
    cursor: col-resize;
    touch-action: none;
  }

  .resizer::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 2px;
    background: var(--accent);
    opacity: 0;
    transition: opacity 0.15s ease;
  }

  .resizer.on::after,
  .resizer:focus-visible::after {
    opacity: 1;
  }

  @media (hover: hover) {
    .resizer:hover::after {
      opacity: 0.5;
    }
  }

  /* The bar's terminal wells (the signal, the log): sunk as the stage's
     strips are, in the monospace. */
  .inside :global(.term) {
    padding: 9px 11px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--track) calc(var(--track-ink) * 1.4), var(--under));
    box-shadow: var(--well);
    color: var(--fg);
    font: 0.76rem/1.5 var(--font-mono);
    font-variant-ligatures: none;
  }

  @media (max-width: 760px) {
    .resizer {
      display: none;
    }
  }

  .sheet-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    /* The foot moves as the drawer does (its times, and a sine in and out). */
    transition:
      opacity 0.25s var(--ease),
      padding-bottom 0.375s cubic-bezier(0.37, 0, 0.63, 1);
  }

  .app.grabbing .sheet-body {
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .stage,
    .sheet-body {
      transition: none;
    }
  }

  .jams {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .jams.away {
    display: none;
  }

  .app.full .sheet-body {
    opacity: 0;
    pointer-events: none;
  }

  /* Full view: the bars and the panel shrink away; only the stage stays. */
  .app.full {
    grid-template-columns: minmax(0, 1fr) 0px;
    grid-template-rows: 0px minmax(0, 1fr) 0px;
  }

  .app.full .sheet {
    border-left: none;
  }

  /* Phone: the stack becomes a bottom sheet under the stage. Its row
     never goes below the peek, the grabber's height: in full view the
     panel stays as just its grabber, to pull it back up by. */
  @media (max-width: 760px) {
    .app {
      --peek: calc(22px + env(safe-area-inset-bottom));
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: var(--top-h, auto) minmax(0, 52fr) minmax(var(--peek), 48fr) var(--status-h, auto);
      grid-template-areas: 'top' 'stage' 'sheet' 'status';
    }

    .app.expanded {
      grid-template-rows: var(--top-h, auto) minmax(0, 22fr) minmax(var(--peek), 78fr) var(--status-h, auto);
    }

    .app.full {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: 0px minmax(0, 100fr) minmax(var(--peek), 0fr) 0px;
    }

    /* The sheet's rounded top overlaps the stage by its radius; the
       preview stops above it, or a zoomed picture's bottom edge could
       never be panned into view (Phil, 2026-11-25). */
    .stage {
      --under-sheet: var(--radius-window);
    }

    /* A phone's panel is not at the bar. */
    .sheet::before {
      content: none;
    }

    /* A bottom sheet: rounded top corners over the stage, with a grabber. */
    .sheet {
      border-left: none;
      border-radius: var(--radius-window) var(--radius-window) 0 0;
      margin-top: calc(-1 * var(--radius-window));
      /* Raised, its shadow falling up, over the photo. */
      box-shadow: var(--rims), 0 -4px 20px rgb(0 0 0 / var(--raised-shadow));
      position: relative;
      z-index: 1;
      transition:
        margin-top 0.38s var(--ease),
        box-shadow 0.38s var(--ease);
    }

    .grabber {
      display: block;
      flex: none;
    }

    .sheet-body {
      transition-duration: 0.25s, 0.3s;
    }

    /* Cropping: the crop screen to the foot of the screen, over the
       panel's place, as photoRx's covers it. The panel shrinks away
       grabber and all: there is nothing to pull up until Crop or Cancel. */
    .app.cropping {
      --peek: 0px;
    }

    .app.cropping .stage {
      --under-sheet: 0px;
    }

    .app.cropping .sheet {
      margin-top: 0;
      box-shadow: none;
    }
  }
</style>
