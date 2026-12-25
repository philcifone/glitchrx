<!-- RX-UI: the list of steps, also in photoRx, drifted. -->
<script lang="ts">
  // The step stack: the recipe-wide sample settings (Audacity's Import Raw
  // Data choices) and the steps in order. Effects are added from the add
  // tab on the panel's right edge (EdgeTab, D-86), on a phone and a desktop
  // alike (Phil, 2026-12-19: the desktop's effect rail, D-87, is cut).
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronsDownUp from '@lucide/svelte/icons/chevrons-down-up';
  import ChevronsUpDown from '@lucide/svelte/icons/chevrons-up-down';
  import Pencil from '@lucide/svelte/icons/pencil';
  import { tip } from 'rx-ui/hold';
  import { blocksOf, isPreset } from '../lib/groups';
  import JamGroupPanel from './JamGroupPanel.svelte';
  import { tick } from 'svelte';
  import { fitNames } from '../lib/rowfit';
  import { JAM } from '../lib/words';
  import { app } from '../lib/app.svelte';
  import { revealIn } from 'rx-ui/scroll';
  import EdgeTab from './EdgeTab.svelte';
  import { edgeTab } from '../lib/edgetab.svelte';
  import StepCard from './StepCard.svelte';
  import StepEditList from './StepEditList.svelte';
  import SmushedCard from './SmushedCard.svelte';
  import SmushLine from './SmushLine.svelte';
  import PicturesCard from './PicturesCard.svelte';
  import MaskList from 'rx-ui/MaskList.svelte';
  import SoundsCard from './SoundsCard.svelte';
  import SourceCard from './SourceCard.svelte';

  let list = $state<HTMLOListElement>();
  /** Edit mode (held on a step): one line per step, select several, drag to reorder. */
  const editing = $derived(app.editingSteps);

  // Nothing left to edit: back to the cards.
  $effect(() => {
    if (editing && app.recipe.steps.length === 0) app.stopEditingSteps();
  });
  /** The panel's area: the add tab sits at its foot. */
  let wrap = $state<HTMLDivElement>();

  /** The cards above the jams. */
  let top = $state<HTMLDivElement>();

  /** Add a step and bring its card into view. */
  export async function add(effect: string) {
    app.addStep(effect);
    await tick();
    revealIn(list?.lastElementChild);
  }

  // The stack as blocks: loose steps, and preset groups holding theirs.
  const blocks = $derived(blocksOf(app.recipe.steps, app.recipe.groups));
</script>

<!-- The list is a well (depth.css): its shade comes from the edges here, or
     in Edit mode from the header and the bar at the foot. -->
<div class="wrap" class:well-frame={!editing} bind:this={wrap}>
<!-- The cards make room for the add tab as it comes out. -->
<div
  class="stack scroll-well"
  class:editing
  class:tab-drag={edgeTab.drag !== null}
  class:tab-gentle={edgeTab.gentle}
  style:--room={edgeTab.room}
>
  <!-- The Source card (0.10.1): how the photo becomes sound, and the
       libraries; it replaced the Encoding and Canvas cards. -->
  <!-- Editing the list is a focus mode (Phil, 2026-11-27, D-81): the
       cards and the palette step aside, and the Jams bar stays pinned. -->
  {#if !editing}
    <!-- `clear`: they keep their full width while the add tab is out. -->
    <div class="top" class:clear={!edgeTab.tight} bind:this={top}>
      <SourceCard />
      {#if app.doc}
        <PicturesCard />
        <SoundsCard />
      {/if}
      <!-- The setlist's named masks (rx-ui): here once there is one. -->
      <MaskList host={app} usable={!!app.doc && !app.cropping} words={JAM} />
    </div>
  {/if}

  <!-- The list's title bar: a card as wide as the Source card, its keys in
       line with that card's. In Edit mode the row stays pinned as the list
       scrolls, and its Edit key lights and ends the mode. -->
  <div class="head" class:lip={editing}>
    <div class="bar-card">
      <!-- With how many are selected in Edit mode (0.10.0: up here, which
           left the bar room for Group). -->
      <h2 class="serif">
        Jams{#if editing && app.pickedLive.length}<span class="count">&nbsp;· {app.pickedLive.length} selected</span>{/if}
      </h2>
      <!-- Fold every card shut or open them all, and Edit mode, which
           holding a step also starts (Phil, 2026-11-25). Keys whose icon is
           the light (rx-ui's .glow): lit while every card is folded, and in
           Edit mode, which the same key ends. -->
      <button
        class="key raised glow"
        class:lit={app.allCollapsed}
        {@attach tip}
        onclick={() => app.setAllCollapsed(!app.allCollapsed)}
        disabled={editing || !app.recipe.steps.length}
        title={app.allCollapsed ? 'Expand all jams' : 'Collapse all jams'}
        aria-label={app.allCollapsed ? 'Expand all jams' : 'Collapse all jams'}
      >
        <!-- Carets pointing apart open everything; pointing together fold it. -->
        {#if app.allCollapsed}<ChevronsUpDown size={20} strokeWidth={1.75} />{:else}<ChevronsDownUp size={20} strokeWidth={1.75} />{/if}
      </button>
      <button
        class="key raised glow"
        class:lit={editing}
        {@attach tip}
        onclick={() => (editing ? app.stopEditingSteps() : app.startEditingSteps())}
        disabled={!app.recipe.steps.length}
        aria-pressed={editing}
        title={editing ? 'Done: back to the cards (or hold a jam)' : 'Edit the list: select, reorder, duplicate, remove (or hold a jam)'}
        aria-label="Edit the list of jams"
      >
        <Pencil size={19} strokeWidth={1.75} />
      </button>
    </div>
  </div>

  {#if editing}
    <StepEditList />
  {:else}

  {#if app.recipe.smush}<SmushedCard />{/if}
  <!-- The smush line (0.10.0): drag it down past jams to smush them. -->
  <SmushLine {list} />
  <ol class="steps" bind:this={list} {@attach fitNames}>
    {#each blocks as b (b.kind === 'step' ? b.step.uid : b.group.id)}
      {#if b.kind === 'step'}
        <li><StepCard step={b.step} index={b.i} /></li>
      {:else if !isPreset(b.group)}
        <JamGroupPanel group={b.group} steps={b.steps} />
      {:else}
        {@const id = b.group.id}
        {@const preset = b.group.preset}
        {@const modified = app.groupModified(id)}
        <li class="group" aria-label="From setlist {preset}">
          <div class="ghead">
            <span class="gname">
              <span class="from">From setlist</span>
              <span class="serif pname">{preset}</span>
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
              title="Save these jams as the setlist {preset}"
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
        No jams yet. <span class="wide-only">Click + on the right edge to add an effect</span><span class="phone-only">Tap + on the right edge to add an effect</span>;
        jams run top to bottom.
      </li>
    {/each}
  </ol>
  {/if}
</div>

<!-- Away in Edit mode, and while painting a mask or a pull: it would sit
     on the painting tools. -->
<!-- Away too while the photo fills the window (cropping, full view): on a
     desktop the panel's column shrinks to nothing but keeps its height, so
     the tab would still fit, over the photo. -->
<EdgeTab anchor={wrap} away={editing || app.drawing || !!app.collage || !!app.cropping || app.fullView} {top} onpick={add} />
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
  }

  /* Room for the add tab (D-86), on a phone and a desktop, left-justified:
     a narrow margin while it is tucked away (24px: its sliver and chevron
     sit in it, the chevron reaching about 21px in), and its width (34px)
     and a gap, 44px in all, while it is out. The cards follow the tab a
     moment behind it; slower and even when it goes back on its own; under
     a finger they follow the finger. */
  .stack:not(.editing) {
    padding-right: calc(24px + var(--room, 0) * 20px);
    transition: padding-right 0.38s cubic-bezier(0.32, 0.72, 0, 1) 0.04s;
  }

  .stack.tab-gentle:not(.editing) {
    transition: padding-right 0.5s cubic-bezier(0.37, 0, 0.63, 1) 0.07s;
  }

  .stack.tab-drag:not(.editing) {
    transition: none;
  }

  /* The cards above the jams stand above the tab, so they keep their width:
     they take back the room the list gives up, in step with it. */
  .stack:not(.editing) .top.clear {
    margin-right: calc(var(--room, 0) * -20px);
    transition: margin-right 0.38s cubic-bezier(0.32, 0.72, 0, 1) 0.04s;
  }

  .stack.tab-gentle:not(.editing) .top.clear {
    transition: margin-right 0.5s cubic-bezier(0.37, 0, 0.63, 1) 0.07s;
  }

  .stack.tab-drag:not(.editing) .top.clear {
    transition: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .stack:not(.editing),
    .stack:not(.editing) .top.clear {
      transition: none;
    }
  }

  /* The list's own gap, which the folded Pictures and Sounds cards count on. */
  .top {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .head {
    flex: none; /* or a long list squashes it */
  }

  .bar-card {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 10px 10px 14px;
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
  }

  /* A title, in the font of the jams' names and as big. */
  .head h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 1.05rem;
    font-weight: 400;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .head .count {
    font-family: var(--font);
    font-size: 0.85rem;
    color: var(--accent);
  }

  /* The size of the Source card's zoom key. */
  .head .key {
    flex: none;
    width: 40px;
    min-height: 36px;
    padding: 0;
  }

  .head .key:disabled {
    opacity: 0.45;
  }

  /* In focus mode the title bar stays at the top of the panel while the
     list scrolls under it; the selection bar does the same at the foot. Its
     plate reaches past the card to the panel's edges. */
  .stack.editing .head {
    position: sticky;
    top: -12px; /* the panel's top padding: flush with its edge */
    z-index: 2;
    margin: -12px calc(-1 * var(--pad)) -6px;
    padding: 6px var(--pad);
    --under: var(--pane, var(--bg));
    background: var(--under);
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
