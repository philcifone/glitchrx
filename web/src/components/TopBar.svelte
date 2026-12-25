<!-- RX-UI: the bar and its tabs, copied in all three apps. -->
<script lang="ts">
  // The top bar, as on the site (Phil, 2026-11-30): "glitchRx" in a dark
  // tab hanging from the top-left corner, its mirror image at the top right
  // as the green Export button, and between them a frosted bar in the
  // cards' color. The tools sit in the middle, Settings just left of
  // Export. On phones Open, Setlists and Settings are in the menu the name
  // tab pulls down (PullTab.svelte), and the bar keeps Undo and Redo,
  // beside Export as in photoRx's editor.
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
  import { MediaQuery } from 'svelte/reactivity';
  import Check from '@lucide/svelte/icons/check';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import ListRestart from '@lucide/svelte/icons/list-restart';
  import Download from '@lucide/svelte/icons/download';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import SquareSplitHorizontal from '@lucide/svelte/icons/square-split-horizontal';
  import Settings from '@lucide/svelte/icons/settings';
  import { app } from '../lib/app.svelte';
  import HangingTab from './HangingTab.svelte';
  import PullTab from './PullTab.svelte';
  import { hangingCurve } from '../lib/edgetab';

  let {
    onopen,
    onexport,
    onpresets,
    onsettings,
  }: { onopen: () => void; onexport: () => void; onpresets: () => void; onsettings: () => void } = $props();

  // The tabs are drawn by HangingTab, their corners bending exactly as the
  // add tab's do (Phil, 2026-11-30; the geometry is in lib/edgetab.ts).
  // They are measured, because their depth changes in a home-screen app
  // (they reach up behind the status bar) and their width with the screen;
  // the curve leaves the Export tab room for its icon.
  const DEPTH = 48; // px below the safe area: the bar's 44, and 4 more (the family's 44/48, 2026-12-01; was 52/58)
  let tabH = $state(DEPTH);
  let nameW = $state(124);
  let endW = $state(124);
  /** Where the labels go too (the styles below): the name tab pulls down. */
  const phone = new MediaQuery('max-width: 599px');
  let pullW = $state(142);
  const curve = $derived(hangingCurve(tabH, Math.min(52, Math.min(phone.current ? pullW : nameW, endW) - 24)));

  /** The collage jam being worked on, while nothing of it is being drawn. */
  const collage = $derived(app.collage ? app.step(app.collage.id) : undefined);
  const drawing = $derived(app.maskTarget ?? app.pullTarget ?? collage);

  // Done turns back into Export under the finger, so for half a second
  // after it the second tap of a double tap does nothing.
  let doneAt = -Infinity;
  function done(pull: boolean) {
    doneAt = performance.now();
    if (collage) app.stopCollage();
    else if (pull) app.stopPulling();
    else app.stopMasking();
  }
  function startExport() {
    if (performance.now() - doneAt > 500) onexport();
  }
</script>

<header style:--name-w={phone.current ? `${pullW}px` : null} style:--flare="{curve.s.toFixed(2)}px" style:--tab-h="{DEPTH}px">
  <!-- The name, in its dark tab at the left. -->
  {#if phone.current}
    <PullTab onopen={drawing ? null : onopen} onpresets={!drawing && app.config?.presets ? onpresets : null} {onsettings} version={app.config?.version} depth={DEPTH} safe={Math.max(0, tabH - DEPTH)} bind:width={pullW} />
  {:else}
    <div class="tab name" bind:clientWidth={nameW}>
      <HangingTab id="tab-name" w={nameW} h={tabH} visible={DEPTH}><h1>glitchRx</h1></HangingTab>
    </div>
  {/if}

  {#if drawing}
    {@const pull = !app.maskTarget && !collage}
    <div class="middle editing">
      <div class="mode" class:pull role="status">
        {#if pull}<span class="kind">Pull</span>{/if}
        <span class="what">
          {#if app.maskTarget}{app.maskTarget.title}{app.maskTarget.off ? ' (off)' : ''}
          {:else if collage}Jam {app.recipe.steps.indexOf(collage) + 1}: {app.stepName(collage)}
          {:else if app.pullTarget}Jam {app.pullTarget.n}: {app.stepName(app.pullTarget.step)}{app.pullTarget.step.enabled ? '' : ' (off)'}{/if}
        </span>
      </div>
      <div class="tools">
        <!-- Holding the photo paints here, so comparing has its own button. -->
        <button
          class="icon-btn flat compare"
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
        <button class="icon-btn flat" onclick={() => app.undo()} disabled={!app.canUndo} title="Undo the last stroke (Ctrl+Z)" aria-label="Undo">
          <Undo2 size={18} strokeWidth={1.75} />
        </button>
        <button class="icon-btn flat" onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">
          <Redo2 size={18} strokeWidth={1.75} />
        </button>
      </div>
    </div>
    <button
      class="tab end"
      bind:clientHeight={tabH}
      bind:clientWidth={endW}
      onclick={() => done(pull)}
      title={pull ? 'Done pulling (Enter)' : collage ? 'Done (Enter)' : 'Done painting (Enter)'}
      aria-label="Done"
    >
      <HangingTab id="tab-done" w={endW} h={tabH} visible={DEPTH} flip><Check size={20} strokeWidth={2} /><span class="label">Done</span></HangingTab>
    </button>
  {:else}
    <div class="middle">
      <div class="tools">
        <!-- On phones these are in the name tab's menu, as Settings is. -->
        {#if !phone.current}
          <button class="icon-btn flat open" onclick={onopen} title="Open a photo" aria-label="Open">
            <FolderOpen size={18} strokeWidth={1.75} />
            <span class="label">Open</span>
          </button>
          {#if app.config?.presets}
            <button class="icon-btn flat" onclick={onpresets} title="Setlists: your saved jams" aria-label="Setlists">
              <ListRestart size={18} strokeWidth={1.75} />
            </button>
          {/if}
        {/if}
        <button class="icon-btn flat" onclick={() => app.undo()} disabled={!app.canUndo} title="Undo (Ctrl+Z)" aria-label="Undo">
          <Undo2 size={18} strokeWidth={1.75} />
        </button>
        <button class="icon-btn flat" onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">
          <Redo2 size={18} strokeWidth={1.75} />
        </button>
        <!-- Beside Export; on phones it is in the name tab's menu. -->
        {#if !phone.current}
          <button class="icon-btn flat settings" onclick={onsettings} title="Settings: appearance, folders" aria-label="Settings">
            <Settings size={18} strokeWidth={1.75} />
          </button>
        {/if}
      </div>
    </div>
    <!-- Export, in the name tab's mirror image, green. -->
    <button class="tab end" bind:clientHeight={tabH} bind:clientWidth={endW} onclick={startExport} disabled={!app.doc || !!app.exportRun} title="Export" aria-label="Export">
      <HangingTab id="tab-end" w={endW} h={tabH} visible={DEPTH} flip><Download size={18} strokeWidth={2} /><span class="label">Export</span></HangingTab>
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

  /* Nothing falls on the photo: App draws the bar's shadow on the stage,
     under it, and a tab's ends at its own foot (its side, 4px, is part of
     it). The menu pulled down does cast one. On a wide screen the green tab
     is over the jams' panel, and keeps its. */
  header :global(:is(.name.tab, .pull:not(.out) .tab) .side) {
    clip-path: inset(-40px -40px -4px);
  }
  @media (max-width: 760px) {
    .end :global(.side) {
      clip-path: inset(-40px -40px -4px);
    }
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
    width: 100%;
    /* Up through the safe area (home-screen mode) and down past the bar. */
    margin-top: calc(-1 * var(--safe-top));
    height: calc(var(--tab-h) + var(--safe-top));
    /* The words: level with the bar's icons, in its middle rather than the
       tab's, and centered on the visible body, the screen's edge to the
       curve's middle. */
    --foot: calc(var(--tab-h) - var(--bar-h));
  }

  /* The name: the dark page background and a light grey, the same in
     light and dark mode. */
  .name {
    --tab-face: #1d2021;
    --cap-pad: var(--safe-top) calc(var(--flare) / 2) var(--foot) var(--safe-left);
    grid-column: 1;
    color: #d5c4a1;
  }

  .name h1 {
    font-size: 1.15rem;
    white-space: nowrap;
  }

  /* Export (or Done): the name tab's mirror image, in the accent. */
  .end {
    --tab-face: var(--accent);
    --cap-pad: var(--safe-top) var(--safe-right) var(--foot) calc(var(--flare) / 2);
    grid-column: 3;
    grid-row: 1;
    min-height: 0;
    padding: 0;
    background: none;
    color: var(--accent-fg);
    font-weight: 600;
    /* Only the painted tab takes taps (HangingTab.svelte), not the empty
       corner above its curve, which on phones lies just right of Settings. */
    pointer-events: none;
  }

  /* Its word in the heading face, regular weight (Young Serif has one;
     Phil, 2026-12-07). */
  .end .label {
    font-family: var(--font-head);
    font-weight: 400;
  }

  .end:disabled {
    --tab-face: color-mix(in srgb, var(--accent) 45%, var(--fg-dim));
    opacity: 1;
    color: color-mix(in srgb, var(--accent-fg) 60%, transparent);
    cursor: default;
  }

  .end:focus-visible {
    outline: none;
  }

  .end:focus-visible :global(.words) {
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
     centering. */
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

  .tools .icon-btn {
    touch-action: none;
  }

  /* With a mouse the icons stand closer than a finger needs. */
  @media (pointer: fine) {
    .tools .icon-btn {
      min-width: 34px;
      min-height: 34px;
    }
  }

  .tools .open {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding-inline: 8px;
    font-weight: 500;
  }

  /* Text labels only where there is room: tablets and desktops. Every
     phone, up to a Pro Max at 430 px, gets icons, and Export becomes a
     narrower tab around its icon. */
  @media (max-width: 599px) {
    header {
      --end-w: 68px;
    }
    .label {
      display: none;
    }
    /* The mask screen names what is masked. */
    .mode .what,
    .mode:not(.pull) {
      display: none;
    }
    /* Undo and Redo stand beside the green tab, where photoRx's editor has
       them: keys of 44 px, the last 4 px from the tab. While drawing, compare
       comes before them, and "Pull" takes the room that is left. */
    header {
      --tool-w: 44px;
      --tool-gap: 8px;
      --tool-end: 4px;
    }
    .middle {
      margin-inline-end: 0;
      padding-inline-end: var(--tool-end);
      justify-content: flex-end;
      gap: 0;
    }
    .tools {
      gap: var(--tool-gap);
    }
    /* A width, not a flex-basis: Safari leaves a basis out when it sizes
       the row, which then runs under the green tab. */
    .tools > button {
      flex: none;
      width: var(--tool-w);
      min-width: 0;
      padding-inline: 0;
      justify-content: center;
    }
    .tools :global(svg) {
      width: 20px;
      height: 20px;
    }
    .mode.pull {
      flex: 1;
      justify-content: center;
    }
  }

  /* Phones up to the Pro Max (430 px): tighter, still tappable. */
  @media (max-width: 429px) {
    header {
      --end-w: 64px;
      --tool-gap: 0px;
      --tool-end: 2px;
    }
  }

  @media (max-width: 359px) {
    header {
      --end-w: 52px;
    }
  }

  /* No room for the word between the name tab and the keys. */
  @media (max-width: 379px) {
    .kind {
      display: none;
    }
  }
</style>
