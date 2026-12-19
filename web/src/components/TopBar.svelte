<script lang="ts">
  // The top bar, as on the site (Phil, 2026-11-30): "glitchRx" in a dark
  // tab hanging from the top-left corner, its mirror image at the top right
  // as the green Export button, and between them a frosted bar in the
  // cards' color. The tools sit in the middle, Settings just left of
  // Export (on phones, the fifth of an evenly spaced row).
  //
  // While a mask or pull is being drawn it becomes an edit bar, as in iOS:
  // what is being drawn, compare, undo and redo in the middle, and the
  // right tab turns into Done. Open and Export wait until drawing is done.
  //
  // The tabs are the add tab's shape turned to hang from the top edge
  // (docs: ~/.claude/patterns/edge-tab.md): flush against the screen's
  // side, so only the inner end curves, in one cubic Bezier from the tab's
  // foot up to the top edge, tangent to both. They reach a little below
  // the bar.
  import Check from '@lucide/svelte/icons/check';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import ListRestart from '@lucide/svelte/icons/list-restart';
  import Download from '@lucide/svelte/icons/download';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import SquareSplitHorizontal from '@lucide/svelte/icons/square-split-horizontal';
  import Settings from '@lucide/svelte/icons/settings';
  import { app } from '../lib/app.svelte';
  import { hangingCurve, hangingPath } from '../lib/edgetab';

  let {
    onopen,
    onexport,
    onpresets,
    onsettings,
  }: { onopen: () => void; onexport: () => void; onpresets: () => void; onsettings: () => void } = $props();

  // A tab is a plain block for its flat part and, at its inner end, the
  // curve, drawn on its own so it keeps its shape whatever the tab's width.
  // Its corners bend exactly as the add tab's do (Phil, 2026-11-30; the
  // geometry is in lib/edgetab.ts). The tabs are measured, because their
  // depth changes in a home-screen app (they reach up behind the status
  // bar) and their width with the screen; the curve leaves the Export tab
  // room for its icon.
  const DEPTH = 48; // px below the safe area: the bar's 44, and 4 more (the family's 44/48, 2026-12-01; was 52/58)
  let tabH = $state(DEPTH);
  let nameW = $state(124);
  let endW = $state(124);
  const curve = $derived.by(() => {
    const { s, k } = hangingCurve(tabH, Math.min(52, Math.min(nameW, endW) - 24));
    return { s, path: hangingPath(tabH, s, k), box: `0 0 ${(s + 1).toFixed(2)} ${tabH}` };
  });

  const drawing = $derived(app.maskTarget ?? app.pullTarget);
</script>

<header style:--flare="{curve.s.toFixed(2)}px" style:--tab-h="{DEPTH}px">
  <!-- The name, in its dark tab at the left. -->
  <div class="tab name" bind:clientHeight={tabH} bind:clientWidth={nameW}>
    <svg viewBox={curve.box} preserveAspectRatio="none" aria-hidden="true"><path d={curve.path} /></svg>
    <h1>glitchRx</h1>
  </div>

  {#if drawing}
    {@const pull = !app.maskTarget}
    <div class="middle editing">
      <div class="mode" role="status">
        <span class="kind">{pull ? 'Pull' : 'Mask'}</span>
        <span class="what">
          {#if app.maskTarget}{app.maskTarget.title}{app.maskTarget.off ? ' (off)' : ''}
          {:else if app.pullTarget}Jam {app.pullTarget.n}: {app.stepName(app.pullTarget.step)}{app.pullTarget.step.enabled ? '' : ' (off)'}{/if}
        </span>
      </div>
      <div class="tools">
        <!-- Holding the photo paints here, so comparing has its own button. -->
        <button
          class="icon compare"
          class:on={app.comparing}
          onpointerdown={(e) => {
            (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
            app.compare(true);
          }}
          onpointerup={() => app.compare(false)}
          onpointercancel={() => app.compare(false)}
          onlostpointercapture={() => app.compare(false)}
          oncontextmenu={(e) => e.preventDefault()}
          title="Hold to see the original (or hold the \ key)"
          aria-label="Hold to see the original"
        >
          <!-- The disc that fills while held: a circle centred on the icon,
               whatever shape the button's touch area is. -->
          <span class="disc"><SquareSplitHorizontal size={18} strokeWidth={1.75} /></span>
        </button>
        <button class="icon" onclick={() => app.undo()} disabled={!app.canUndo} title="Undo the last stroke (Ctrl+Z)" aria-label="Undo">
          <Undo2 size={18} strokeWidth={1.75} />
        </button>
        <button class="icon" onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">
          <Redo2 size={18} strokeWidth={1.75} />
        </button>
      </div>
    </div>
    <button
      class="tab end"
      bind:clientWidth={endW}
      onclick={() => (pull ? app.stopPulling() : app.stopMasking())}
      title={pull ? 'Done pulling (Enter)' : 'Done painting (Enter)'}
      aria-label="Done"
    >
      <svg viewBox={curve.box} preserveAspectRatio="none" aria-hidden="true"><path d={curve.path} /></svg>
      <span class="in"><Check size={20} strokeWidth={2} /><span class="label">Done</span></span>
    </button>
  {:else}
    <div class="middle">
      <div class="tools">
        <button class="plain" onclick={onopen} title="Open a photo" aria-label="Open">
          <FolderOpen size={18} strokeWidth={1.75} />
          <span class="label">Open</span>
        </button>
        {#if app.config?.presets}
          <button class="icon" onclick={onpresets} title="Setlists: your saved jams" aria-label="Setlists">
            <ListRestart size={18} strokeWidth={1.75} />
          </button>
        {/if}
        <button class="icon" onclick={() => app.undo()} disabled={!app.canUndo} title="Undo (Ctrl+Z)" aria-label="Undo">
          <Undo2 size={18} strokeWidth={1.75} />
        </button>
        <button class="icon" onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">
          <Redo2 size={18} strokeWidth={1.75} />
        </button>
        <!-- Beside Export on wider screens; the fifth of the row on phones. -->
        <button class="icon settings" onclick={onsettings} title="Settings: appearance, folders" aria-label="Settings">
          <Settings size={18} strokeWidth={1.75} />
        </button>
      </div>
    </div>
    <!-- Export, in the name tab's mirror image, green. -->
    <button class="tab end" bind:clientWidth={endW} onclick={onexport} disabled={!app.doc || !!app.exportRun} title="Export" aria-label="Export">
      <svg viewBox={curve.box} preserveAspectRatio="none" aria-hidden="true"><path d={curve.path} /></svg>
      <span class="in"><Download size={18} strokeWidth={2} /><span class="label">Export</span></span>
    </button>
  {/if}
</header>

<style>
  header {
    /* The bar, and the tabs that hang a little below it. The name tab is
       sized for its word; the Export tab mirrors it where there is room for
       its label, and is narrower where it is an icon. */
    --bar-h: 44px;
    --name-w: 140px;
    --end-w: 140px;
    --safe-top: env(safe-area-inset-top);
    --safe-left: env(safe-area-inset-left);
    --safe-right: env(safe-area-inset-right);

    /* Fixed, not a grid item: in a home-screen app on iOS, a bar that is
       part of the layout draws blurred on start (iOS's own top-edge
       effect), and a fixed one does not (tested on Phil's iPhone,
       2026-12-19; ~/.claude/patterns/pwa.md; photoRx 0.17.0). The shell's
       'top' row is kept, empty, the same height (App.svelte's --top-h),
       so nothing below it moves. */
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    z-index: 2;
    display: grid;
    grid-template-columns:
      calc(var(--name-w) + var(--safe-left))
      minmax(0, 1fr)
      calc(var(--end-w) + var(--safe-right));
    grid-template-rows: var(--bar-h);
    align-items: center;
    padding-top: var(--safe-top);
    color: var(--fg);
  }

  /* The bar itself: the cards' color, frosted, on a layer behind the
     contents (Phil, 2026-11-30, as on the site). It runs from under one
     tab's flat part to under the other's, beneath the whole curve, and
     none of it shows beyond them. */
  header::before {
    content: '';
    position: absolute;
    inset: 0 calc(var(--safe-right) + max(0px, var(--end-w) - var(--flare) - 6px)) 0
      calc(var(--safe-left) + max(0px, var(--name-w) - var(--flare) - 6px));
    z-index: -1;
    border-bottom: 1px solid var(--line);
    background: color-mix(in srgb, var(--card) 78%, transparent);
    /* Only the standard property: the build adds Safari's -webkit- copy
       (cssTarget in vite.config.ts). */
    backdrop-filter: saturate(180%) blur(20px);
  }

  /* Without backdrop filters, the cards' color, solid. */
  @supports not (backdrop-filter: blur(1px)) {
    header::before {
      background: var(--card);
    }
  }

  /* ---- The tabs ---------------------------------------------------- */

  .tab {
    position: relative;
    align-self: start;
    /* Up through the safe area (home-screen mode) and down past the bar. */
    margin-top: calc(-1 * var(--safe-top));
    height: calc(var(--tab-h) + var(--safe-top));
    padding-top: var(--safe-top);
    display: grid;
    align-items: center;
    filter: drop-shadow(0 2px 6px rgb(0 0 0 / 0.25));
  }

  /* The flat part, up to where the curve starts... */
  .tab::before {
    content: '';
    position: absolute;
    inset: 0 var(--flare) 0 0;
    background: var(--fill);
  }

  /* ...and the curve, its own fixed length. */
  .tab svg {
    position: absolute;
    top: 0;
    left: calc(100% - var(--flare) - 1px);
    width: calc(var(--flare) + 1px);
    height: 100%;
    fill: var(--fill);
  }

  /* Each tab's contents are centered on its visible body: from the
     screen edge to the middle of its curve, which is about where the
     curve crosses the line the icons sit on. */

  /* The name: the dark page background and a light grey, the same in
     light and dark mode. */
  .name {
    grid-column: 1;
    padding-left: var(--safe-left);
    padding-right: calc(var(--flare) / 2);
    justify-items: center;
    color: #d5c4a1;
  }

  .name {
    --fill: #1d2021;
  }

  /* Level with the bar's icons, in the bar's middle rather than the tab's. */
  .name h1,
  .end .in {
    position: relative;
    margin-bottom: calc(var(--tab-h) - var(--bar-h));
  }

  .name h1 {
    font-size: 1.15rem;
    white-space: nowrap;
  }

  /* Export (or Done): the name tab's mirror image, in the accent. */
  .end {
    grid-column: 3;
    min-height: 0;
    border: 0;
    border-radius: 0;
    background: none;
    padding: var(--safe-top) var(--safe-right) 0 calc(var(--flare) / 2);
    justify-items: center;
    color: var(--accent-fg);
    font-weight: 600;
    cursor: pointer;
  }

  /* The mirror image: the flat part from the right edge, the curve at
     the left end, flipped. */
  .end {
    --fill: var(--accent);
  }

  /* Its word in the heading face, regular weight (Young Serif has one;
     Phil, 2026-12-07). */
  .end .label {
    font-family: var(--font-head);
    font-weight: 400;
  }

  .end::before {
    inset: 0 0 0 var(--flare);
  }

  .end svg {
    left: 0;
    transform: scaleX(-1);
  }

  .end .in {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  /* Only the painted tab takes taps, not the empty corner above its
     curve, which on phones lies just right of Settings. (Taps on the
     parts still reach the button's handler.) */
  .end {
    pointer-events: none;
  }

  .end::before,
  .end svg path,
  .end .in {
    pointer-events: auto;
  }

  .end:disabled {
    opacity: 1;
    cursor: default;
  }

  .end:disabled {
    --fill: color-mix(in srgb, var(--accent) 45%, var(--fg-dim));
  }

  .end:disabled .in {
    opacity: 0.6;
  }

  .end:focus-visible {
    outline: none;
  }

  .end:focus-visible .in {
    outline: 2px solid var(--accent-fg);
    outline-offset: 4px;
    border-radius: 6px;
  }

  /* ---- The middle -------------------------------------------------- */

  /* The tools, centered on the bar as it shows: from the middle of one
     tab's curve to the middle of the other's. */
  .middle {
    position: relative;
    grid-column: 2;
    grid-row: 1;
    margin-inline: calc(var(--flare) / -2);
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }

  .tools {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }

  /* Settings sits at the bar's right end, beside Export, outside the
     centering (on phones it joins the row instead, below). */
  .tools .settings {
    position: absolute;
    right: calc(var(--flare) / 2);
  }

  /* While drawing: what is being drawn. The jam's name gives way first. */
  .mode {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .kind {
    flex: none;
    font-family: var(--font-head);
    font-size: 1.05rem;
  }

  .what {
    min-width: 0;
    opacity: 0.75;
    font-size: 0.9rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* The compare button. Held, its disc fills at once: one change, no
     fades. A dim on press, a fade of the fill and an instant change of the
     icon's color all overlapped on iOS, and the icon showed twice, offset,
     halfway through (Phil, 2026-11-24). */
  .tools .compare,
  .tools .compare:active:not(:disabled) {
    opacity: 1;
    transition: none;
    background: none;
  }

  .disc {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 50%;
  }

  .compare.on .disc {
    background: var(--accent);
    color: var(--accent-fg);
  }

  .tools .icon {
    touch-action: none;
    -webkit-touch-callout: none;
  }

  /* Text labels only where there is room: tablets and desktops. Every
     phone, up to a Pro Max at 430 px, gets icons, and Export becomes a
     narrower tab around its icon. */
  @media (max-width: 599px) {
    header {
      --name-w: 122px;
      --end-w: 68px;
    }
    .label {
      display: none;
    }
    .mode .what {
      display: none;
    }
    /* Too narrow for four centered tools and Settings apart: all five
       spread evenly from curve to curve, like an iOS toolbar (Phil,
       2026-11-30). */
    /* Equal buttons, and the row inset by half a button's spare width,
       so the icons themselves are evenly spaced, the gaps at the ends
       included. */
    header {
      --tool-w: 38px;
    }
    .tools {
      flex: 1;
      justify-content: space-evenly;
      gap: 0;
      padding-inline: calc((var(--tool-w) - 18px) / 2);
    }
    .tools > button {
      flex: 0 0 var(--tool-w);
      min-width: 0;
      padding-inline: 0;
      justify-content: center;
    }
    .tools .settings {
      position: static;
    }
    /* While drawing, "Mask" (or "Pull") is the first of the evenly spaced
       items, so it keeps clear of the name tab's curve. */
    .editing {
      justify-content: space-evenly;
      padding-inline: calc((var(--tool-w) - 18px) / 2);
    }
    .editing .tools {
      display: contents;
    }
  }

  /* Phones up to the Pro Max (430 px): tighter, still tappable. */
  @media (max-width: 429px) {
    header {
      --name-w: 114px;
      --end-w: 64px;
    }
    .name h1 {
      font-size: 1.08rem;
    }
  }

  @media (max-width: 359px) {
    header {
      --name-w: 98px;
      --end-w: 52px;
      --tool-w: 34px;
    }
    .name h1 {
      font-size: 0.98rem;
    }
  }
</style>
