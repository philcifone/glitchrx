<script lang="ts">
  // The step stack: the recipe-wide sample settings (Audacity's Import Raw
  // Data choices) and the steps in order. Effects are added from the rail
  // at the window's right edge on a desktop (EffectRail, D-87, through
  // `add` below) and from the add tab on a phone (EdgeTab, D-86).
  import Check from '@lucide/svelte/icons/check';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronsDownUp from '@lucide/svelte/icons/chevrons-down-up';
  import ChevronsUpDown from '@lucide/svelte/icons/chevrons-up-down';
  import Pencil from '@lucide/svelte/icons/pencil';
  import { tip } from '../lib/hold';
  import { blocksOf } from '../lib/groups';
  import { tick } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { revealIn } from '../lib/scroll';
  import { CHANNEL_CHOICES } from '../lib/channels';
  import EdgeTab from './EdgeTab.svelte';
  import { edgeTab } from '../lib/edgetab.svelte';
  import StepCard from './StepCard.svelte';
  import StepEditList from './StepEditList.svelte';
  import PhotoTools from './PhotoTools.svelte';
  import PicturesCard from './PicturesCard.svelte';
  import SoundsCard from './SoundsCard.svelte';
  import MoreInfo from './MoreInfo.svelte';
  import { LAYOUT_CHOICES, layoutName, parseLayout } from '../lib/layout';

  const encodings = $derived(app.config?.encodings ?? []);
  const current = $derived(encodings.find((e) => e.id === app.recipe.encoding));
  /** The setlist's pixel layout (0.10.0), in its parts. */
  const lay = $derived(parseLayout(app.recipe.layout));
  /** Encoding descriptions come from the server in lower case. */
  const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

  let list = $state<HTMLOListElement>();
  /** Edit mode (held on a step): one line per step, select several, drag to reorder. */
  const editing = $derived(app.editingSteps);

  // Nothing left to edit: back to the cards.
  $effect(() => {
    if (editing && app.recipe.steps.length === 0) app.stopEditingSteps();
  });
  /** The panel's area: the add tab sits at its foot. */
  let wrap = $state<HTMLDivElement>();

  /** Add a step and bring its card into view. Also the rail's way in. */
  export async function add(effect: string) {
    app.addStep(effect);
    await tick();
    revealIn(list?.lastElementChild);
  }

  // The stack as blocks: loose steps, and preset groups holding theirs.
  const blocks = $derived(blocksOf(app.recipe.steps, app.recipe.groups));

  /** Where each encoding comes from in audio, for its More info (D-83). */
  const ORIGIN: Record<string, string> = {
    u8: 'In audio: 8-bit WAV files and early PC sound cards.',
    s8: 'In audio: Amiga samples and the trackers that played them.',
    s16le: 'In audio: CD quality, and most WAV files.',
    s16be: 'In audio: AIFF files; the same as s16le with the two bytes swapped.',
    s24le: 'In audio: studio recording depth, in WAV files.',
    s24be: 'In audio: studio recording depth, in AIFF files.',
    ulaw: 'In audio: telephone lines in North America and Japan (G.711), which give quiet sounds more of the 8 bits.',
    alaw: 'In audio: telephone lines in Europe and most of the world (G.711), a close cousin of ulaw.',
  };
</script>

<div class="wrap" bind:this={wrap}>
<!-- On phones the cards make room for the add tab as it comes out. -->
<div
  class="stack"
  class:editing
  class:tab-drag={edgeTab.drag !== null}
  class:tab-gentle={edgeTab.gentle}
  style:--room={edgeTab.room}
>
  <!-- Two cards side by side (Phil, 2026-11-25), each under its heading
       and with its own More info (2026-11-26): how the steps read the
       pixels on the left, the canvas (crop, zoom, work size) on the right. -->
  <!-- Editing the list is a focus mode (Phil, 2026-11-27, D-81): the
       cards and the palette step aside, and the Jams bar stays pinned. -->
  {#if !editing}
  <div class="top" class:alone={!app.doc}>
    <div class="col">
    <h3 class="section-label">Encoding</h3>
    <section class="card sample" aria-label="Encoding">
      <select id="encoding" value={app.recipe.encoding} onchange={(e) => app.setEncoding(e.currentTarget.value)} aria-label="Encoding" title="Encoding: how the jams read the pixels as audio samples">
        {#each encodings as enc (enc.id)}
          <option value={enc.id}>{enc.id}</option>
        {/each}
      </select>
      <div class="segmented" role="radiogroup" aria-label="Channels">
        {#each CHANNEL_CHOICES as [n, name, title] (n)}
          <button
            role="radio"
            aria-checked={app.recipe.channels === n}
            class:on={app.recipe.channels === n}
            onclick={() => app.setChannels(n)}
            {title}
          >
            {name}
          </button>
        {/each}
      </div>
      <!-- Pixel layout (0.10.0): the order the bytes are read in, as
           another file format holds them. BMP has two options of its own. -->
      <span class="sub" id="layout-label">Pixel layout</span>
      <div class="segmented" role="radiogroup" aria-labelledby="layout-label">
        {#each LAYOUT_CHOICES as [b, name, title] (b)}
          <button
            role="radio"
            aria-checked={lay.base === b}
            class:on={lay.base === b}
            onclick={() => app.setLayout(layoutName({ ...lay, base: b }))}
            {title}
          >
            {name}
          </button>
        {/each}
      </div>
      {#if lay.base === 'bmp'}
        <div class="bmp" role="group" aria-label="BMP options">
          <button
            class="chip"
            class:on={lay.palette}
            aria-pressed={lay.palette}
            onclick={() => app.setLayout(layoutName({ ...lay, palette: !lay.palette }))}
            title="8-bit: the picture in 256 colors, one byte a pixel; bending changes which color a pixel points to"
            aria-label="8-bit palette"
          >
            8-bit
          </button>
          <button
            class="chip"
            class:on={lay.padding}
            aria-pressed={lay.padding}
            onclick={() => app.setLayout(layoutName({ ...lay, padding: !lay.padding }))}
            title="Row padding: each row filled out to a multiple of 4 bytes, as BMP files have it; the colors drift from row to row"
            aria-label="Row padding"
          >
            Padding
          </button>
        </div>
      {/if}
      {#if current}
        <MoreInfo>
          {cap(current.describe)}. {ORIGIN[current.id] ?? ''} The encoding decides which bytes make one audio sample and
          where its silence sits, so the same jam looks different in each. Any jam can override it.
          <span class="para">
            The pixel layout is the order the jams read the bytes in, as another file format holds them. Normal is
            top-down rows of red, green and blue. BMP is a Windows bitmap's order: rows bottom-up, so what moves forward
            moves up the picture; blue, green, red; and each row padded to a multiple of 4 bytes, which shifts the colors
            from row to row when the width calls for it. With 8-bit, the picture is first cut to 256 colors and each
            pixel is the number of its color, so bending jumps between colors, and the whole picture comes back in
            those 256. Planar is all the red, then all the green, then all the blue. Masks and opacity still apply in
            the picture's own places. Any jam can override it.
          </span>
        </MoreInfo>
      {/if}
    </section>
    </div>
    {#if app.doc}
      <PhotoTools />
    {/if}
  </div>
  {#if app.doc}
    <PicturesCard />
    <SoundsCard />
  {/if}

  {/if}

  <div class="head">
    <h2 class="section-label">Jams</h2>
    {#if editing}
      <button class="icon" onclick={() => app.stopEditingSteps()} title="Done: back to the cards (or hold a jam)" aria-label="Done"><Check size={20} strokeWidth={1.75} /></button>
    {:else if app.recipe.steps.length}
      <!-- Fold every card shut or open them all, and Edit mode, which
           holding a step also starts (Phil, 2026-11-25). -->
      <button
        class="icon"
        {@attach tip}
        onclick={() => app.setAllCollapsed(!app.allCollapsed)}
        title={app.allCollapsed ? 'Expand all jams' : 'Collapse all jams'}
        aria-label={app.allCollapsed ? 'Expand all jams' : 'Collapse all jams'}
      >
        <!-- Carets pointing apart open everything; pointing together fold it. -->
        {#if app.allCollapsed}<ChevronsUpDown size={20} strokeWidth={1.75} />{:else}<ChevronsDownUp size={20} strokeWidth={1.75} />{/if}
      </button>
      <button
        class="icon"
        {@attach tip}
        onclick={() => app.startEditingSteps()}
        title="Edit the list: select, reorder, duplicate, remove (or hold a jam)"
        aria-label="Edit the list of jams"
      >
        <Pencil size={19} strokeWidth={1.75} />
      </button>
    {/if}
  </div>

  {#if editing}
    <StepEditList />
  {:else}

  <ol class="steps" bind:this={list}>
    {#each blocks as b (b.kind === 'step' ? b.step.uid : b.group.id)}
      {#if b.kind === 'step'}
        <li><StepCard step={b.step} index={b.i} /></li>
      {:else}
        {@const id = b.group.id}
        {@const modified = app.groupModified(id)}
        <li class="group" aria-label="From setlist {b.group.preset}">
          <div class="ghead">
            <span class="gname">
              <span class="from">From setlist</span>
              <span class="serif pname">{b.group.preset}</span>
            </span>
            {#if modified}<span class="badge">Modified</span>{/if}
            <button class="icon" onclick={() => app.moveGroup(id, -1)} disabled={!app.canMoveGroup(id, -1)} title="Move the group up" aria-label="Move the group up">
              <ChevronUp size={18} strokeWidth={1.75} />
            </button>
            <button class="icon" onclick={() => app.moveGroup(id, 1)} disabled={!app.canMoveGroup(id, 1)} title="Move the group down" aria-label="Move the group down">
              <ChevronDown size={18} strokeWidth={1.75} />
            </button>
          </div>
          <ol class="steps inner">
            {#each b.steps as s (s.step.uid)}
              <li><StepCard step={s.step} index={s.i} /></li>
            {/each}
          </ol>
          <div class="gfoot">
            <button class="plain" onclick={() => app.revertGroup(id)} disabled={!modified} title="Back to the setlist's settings">Revert</button>
            <button
              class="plain"
              onclick={() => app.updatePreset(id)}
              disabled={!modified || !app.config?.presets}
              title="Save these jams as the setlist {b.group.preset}"
            >
              Update setlist
            </button>
            <span class="grow"></span>
            <button class="plain" onclick={() => app.ungroup(id)} title="Keep the jams, drop the group">Ungroup</button>
          </div>
        </li>
      {/if}
    {:else}
      <li class="dim none">
        No jams yet. <span class="wide-only">Pick a group on the right, then an effect</span><span class="phone-only">Tap + on the right edge to add an effect</span>;
        jams run top to bottom.
      </li>
    {/each}
  </ol>
  {/if}
</div>

<!-- Phones only. Away in Edit mode, and while painting a mask or a pull:
     it would sit on the painting tools. -->
<EdgeTab anchor={wrap} away={editing || app.drawing} onpick={add} />
</div>

<style>
  /* Edit mode's selection bar is sticky, which honours padding: none at
     the bottom, so the bar sits on the edge. */
  .stack.editing {
    padding-bottom: 0;
  }

  .stack {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: var(--fill-strong) transparent;
    padding: 12px var(--pad);
    padding-bottom: calc(var(--pad) + env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .card {
    background: var(--card);
    border-radius: var(--radius-lg);
    padding: 12px 14px;
  }

  /* Wraps the channel control onto its own line when the panel is narrow. */
  /* Two equal cards; the samples card alone before a photo is open. */
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 8px;
  }

  .top.alone {
    grid-template-columns: minmax(0, 1fr);
  }

  /* A heading over each card. Cards keep their own height, so opening
     More info in one does not stretch the other. */
  .top :global(.col) {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .top :global(.col > .section-label) {
    margin: 0 4px;
  }

  /* Each card: a control on top, a segmented row below. */
  .sample {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 8px;
    padding: 10px;
  }

  .sample select {
    width: 100%;
    min-height: 36px;
  }

  .sample .segmented {
    display: flex;
  }

  .sample .sub {
    margin: 2px 2px -4px;
    font-size: 0.75rem;
    color: var(--fg-dim);
  }

  /* BMP's two options: pills that light up when on. */
  .bmp {
    display: flex;
    gap: 6px;
  }

  .chip {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 4px 8px;
    border-radius: 999px;
    font-size: 0.82rem;
    font-weight: 400;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chip.on,
  .chip.on:hover:not(:disabled) {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .para {
    display: block;
    margin-top: 6px;
  }

  .sample .segmented button {
    flex: 1;
    min-width: 0;
    padding-left: 2px;
    padding-right: 2px;
    font-size: 0.85rem;
  }




  /* The wrapper: the add tab is measured against it. */
  .wrap {
    flex: 1;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .phone-only {
    display: none;
  }

  @media (max-width: 760px) {
    .wide-only {
      display: none;
    }

    .phone-only {
      display: inline;
    }

    /* Room for the add tab (D-86), left-justified: a narrow margin while
       it is tucked away (its sliver and chevron sit in it), its width
       (34px) and a gap while it is out. The cards follow the tab a moment
       behind it; slower and even when it goes back on its own; under a
       finger they follow the finger. */
    .stack:not(.editing) {
      padding-right: calc(20px + var(--room, 0) * 24px);
      transition: padding-right 0.38s cubic-bezier(0.32, 0.72, 0, 1) 0.04s;
    }

    .stack.tab-gentle:not(.editing) {
      transition: padding-right 0.5s cubic-bezier(0.37, 0, 0.63, 1) 0.07s;
    }

    .stack.tab-drag:not(.editing) {
      transition: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .stack:not(.editing) {
      transition: none;
    }
  }

  /* As tall with the buttons as with Done, so nothing jumps between modes. */
  .head {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 0 0 4px;
    min-height: 38px;
  }

  .head h2 {
    flex: 1;
  }

  /* In focus mode the Jams bar stays at the top of the panel while the
     list scrolls under it; the selection bar does the same at the foot. */
  .stack.editing .head {
    position: sticky;
    top: -12px; /* the panel's top padding: flush with its edge */
    z-index: 2;
    margin: -12px calc(-1 * var(--pad)) 0;
    padding: 12px var(--pad) 6px calc(var(--pad) + 4px);
    background: var(--bg);
    border-bottom: var(--hairline);
  }

  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .none {
    padding: 4px;
    font-size: 0.9rem;
  }

  /* A preset group: its cards on a tinted panel, a label above them and
     its actions below. */
  .group {
    background: var(--fill);
    border-radius: calc(var(--radius-lg) + 4px);
    padding: 4px 6px 2px;
  }

  .ghead {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0 6px 8px;
    margin-bottom: 8px;
    border-bottom: var(--hairline);
    min-width: 0;
  }

  .gname {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 6px;
  }

  .from {
    flex: none;
    font-size: 0.72rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  .pname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    flex: none;
    font-size: 0.72rem;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .gfoot {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    padding: 2px 0;
  }

  .gfoot .plain {
    font-size: 0.9rem;
  }

  .grow {
    flex: 1;
  }
</style>
