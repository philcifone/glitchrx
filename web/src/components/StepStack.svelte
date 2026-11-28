<script lang="ts">
  // The step stack: the recipe-wide sample settings (Audacity's Import Raw
  // Data choices), the effect palette, and the steps in order. On phones
  // the palette moves into a sheet behind a floating "+" button, so the
  // steps get the room.
  import X from '@lucide/svelte/icons/x';
  import Check from '@lucide/svelte/icons/check';
  import Plus from '@lucide/svelte/icons/plus';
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
  import EffectPalette from './EffectPalette.svelte';
  import StepCard from './StepCard.svelte';
  import StepEditList from './StepEditList.svelte';
  import PhotoTools from './PhotoTools.svelte';
  import MoreInfo from './MoreInfo.svelte';

  const encodings = $derived(app.config?.encodings ?? []);
  const current = $derived(encodings.find((e) => e.id === app.recipe.encoding));
  /** Encoding descriptions come from the server in lower case. */
  const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

  let list = $state<HTMLOListElement>();
  /** Edit mode (held on a step): one line per step, select several, drag to reorder. */
  const editing = $derived(app.editingSteps);

  // Nothing left to edit: back to the cards.
  $effect(() => {
    if (editing && app.recipe.steps.length === 0) app.stopEditingSteps();
  });
  let sheet: HTMLDialogElement;

  /** Add a step and bring its card into view. */
  async function add(effect: string) {
    if (sheet?.open) sheet.close();
    app.addStep(effect);
    await tick();
    revealIn(list?.lastElementChild);
  }

  // The stack as blocks: loose steps, and preset groups holding theirs.
  const blocks = $derived(blocksOf(app.recipe.steps, app.recipe.groups));

  /** A tap on the backdrop (the dialog element itself) closes the sheet. */
  function backdrop(e: MouseEvent) {
    if (e.target === sheet) sheet.close();
  }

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

<div class="wrap">
<div class="stack" class:editing>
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
      {#if current}
        <MoreInfo>
          {cap(current.describe)}. {ORIGIN[current.id] ?? ''} The encoding decides which bytes make one audio sample and
          where its silence sits, so the same jam looks different in each. Any jam can override it.
        </MoreInfo>
      {/if}
    </section>
    </div>
    {#if app.doc}
      <PhotoTools />
    {/if}
  </div>

  <div class="palette">
    <EffectPalette onpick={add} />
  </div>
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
        No jams yet. <span class="wide-only">Pick an effect above</span><span class="phone-only">Tap + to add an effect</span>;
        jams run top to bottom.
      </li>
    {/each}
  </ol>
  {/if}
</div>

<!-- Hidden while painting a mask: it would sit on the painting tools. -->
<button
  class="primary fab"
  class:away={app.drawing || editing}
  onclick={() => sheet.showModal()}
  disabled={!app.config}
  aria-label="Add an effect"
  title="Add an effect"
>
  <Plus size={26} strokeWidth={2} />
</button>
</div>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog class="add-sheet" bind:this={sheet} onclick={backdrop} aria-labelledby="add-title">
  <div class="sheet-head">
    <h2 id="add-title">Add an effect</h2>
    <button class="icon" onclick={() => sheet.close()} title="Cancel" aria-label="Cancel"><X size={20} strokeWidth={1.75} /></button>
  </div>
  <div class="sheet-body">
    <EffectPalette onpick={add} />
  </div>
</dialog>

<style>
  /* Edit mode has no floating button to keep room for, and its selection
     bar is sticky, which honours padding: none at the bottom, so the bar
     sits on the edge. */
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

  .sample .segmented button {
    flex: 1;
    min-width: 0;
    padding-left: 2px;
    padding-right: 2px;
    font-size: 0.85rem;
  }




  .palette {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* The wrapper keeps the floating button out of the scrolling area. */
  .wrap {
    flex: 1;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .fab,
  .phone-only {
    display: none;
  }

  /* Add sheet: a dialog pinned to the bottom of the screen. */
  .add-sheet {
    margin: auto auto 0;
    width: 100%;
    max-width: 560px;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
    padding-bottom: env(safe-area-inset-bottom);
    background: var(--bg);
  }

  .add-sheet[open] {
    animation: rise 0.22s ease-out;
  }

  @keyframes rise {
    from {
      transform: translateY(100%);
    }
  }

  .sheet-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 10px 4px var(--pad);
  }

  .sheet-head h2 {
    font-size: 1.2rem;
  }

  .sheet-body {
    padding: 8px var(--pad) var(--pad);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  @media (max-width: 760px) {
    .palette,
    .wide-only {
      display: none;
    }

    .phone-only {
      display: inline;
    }

    /* Leave room under the last card for the floating button. */
    .stack {
      padding-bottom: calc(84px + env(safe-area-inset-bottom));
    }

    .fab {
      display: inline-flex;
      position: absolute;
      right: var(--pad);
      bottom: calc(var(--pad) + env(safe-area-inset-bottom));
      width: 56px;
      height: 56px;
      padding: 0;
      border-radius: 50%;
      box-shadow: 0 4px 14px rgb(0 0 0 / 0.3);
      z-index: 2;
    }

    .fab.away {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .add-sheet[open] {
      animation: none;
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
