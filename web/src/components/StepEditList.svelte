<!-- RX-UI: the list being edited, a near copy of photoRx's. -->
<script lang="ts">
  // Edit mode for the step stack (SPEC 9.5, Phase 5a), as in iOS Mail or
  // Reminders: every step on one line, a circle to select it on the left,
  // a grip to drag it on the right. Selected steps can be duplicated or
  // removed together. A group keeps its panel and has a grip of its own, so
  // it drags as a block; a preset group's steps drag only inside it.
  //
  // The step held to start Edit mode comes in selected: its row draws a
  // green ring inside its edge and sinks a little to make room for it, as
  // every selected row does (Phil, 2026-11-25). Rows keep their size.
  //
  // Holding a row lifts it; Done or the lit Edit key leaves Edit mode. The
  // bar at the bottom: select all, Group (Ungroup with one group of the
  // user's selected), then Done, duplicate and remove as icons; holding one
  // shows its name. The count of selected jams is in the pane's header (0.10.0), where the dice used to leave
  // room for it.
  //
  // Dragging is rx-ui's (dragrows): a row goes between others, onto a jam to
  // group the two, into a group and out of it. The list and the picture follow
  // as it goes; letting go is one undo step. animate:flip slides the other rows
  // into place, and the row dragged is the gap where it would land.
  import { flip } from 'svelte/animate';
  import GripVertical from '@lucide/svelte/icons/grip-vertical';
  import Circle from '@lucide/svelte/icons/circle';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Pencil from '@lucide/svelte/icons/pencil';
  import EditBar from 'rx-ui/EditBar.svelte';
  import { app, MAX_JAM_NAME } from '../lib/app.svelte';
  import { blocksOf, isPreset, numbered } from '../lib/groups';
  import { iconFor } from '../lib/icons';
  import { tip } from 'rx-ui/hold';
  import { dragRows, type Dragging } from 'rx-ui/dragrows';
  import { slideAway } from '../lib/slideaway';
  import { JAM } from '../lib/words';
  import type { AnyGroup, StepState } from '../lib/types';

  const blocks = $derived(blocksOf(app.recipe.steps, app.recipe.groups));
  // The selection is the app's (the header counts it); selections whose
  // steps have gone (undo, say) drop out.
  const live = $derived(app.pickedLive);
  const allSelected = $derived(live.length > 0 && live.length === app.recipe.steps.length);

  const isSel = (uid: string) => live.includes(uid);
  // Renaming a jam (D-82): a selected row shows a pencil beside its name;
  // the pencil turns the name into a text field. Enter or leaving the
  // field keeps the name, Escape drops it, and a blank name goes back to
  // the effect's.
  // A group of the user's is renamed the same way, from its header.
  let renaming = $state<string | null>(null);
  let renamingGroup = $state<string | null>(null);
  let draft = $state('');
  function startRename(s: StepState) {
    draft = s.name ?? '';
    renamingGroup = null;
    renaming = s.uid;
  }
  function startGroupRename(id: string) {
    draft = app.jamGroup(id)?.name ?? '';
    renaming = null;
    renamingGroup = id;
  }
  function finishRename(keep: boolean) {
    if (renaming && keep) app.renameStep(renaming, draft);
    if (renamingGroup && keep) app.renameGroup(renamingGroup, draft);
    renaming = null;
    renamingGroup = null;
  }
  /** Focus the field and select what is in it, as iOS does for a rename. */
  function focusIn(el: HTMLInputElement) {
    el.focus();
    el.select();
  }

  function toggle(uid: string) {
    app.picked = isSel(uid) ? live.filter((u) => u !== uid) : [...live, uid];
  }
  function toggleGroup(uids: string[]) {
    const all = uids.every(isSel);
    app.picked = all ? live.filter((u) => !uids.includes(u)) : [...new Set([...live, ...uids])];
  }
  // Select the held step a frame after the list appears, so its ring
  // draws in rather than being there from the start.
  $effect(() => {
    const first = app.editFirst;
    app.editFirst = null;
    if (!first) return;
    const id = requestAnimationFrame(() => {
      if (!isSel(first)) app.picked = [...live, first];
      // The list's rows are shorter than the cards were, so the held jam
      // may now be out of sight: bring it to the middle of the panel.
      document.querySelector(`[data-uid="${first}"]`)?.scrollIntoView({ block: 'center' });
    });
    return () => cancelAnimationFrame(id);
  });

  function selectAll() {
    app.picked = allSelected ? [] : app.recipe.steps.map((s) => s.uid);
  }

  function remove() {
    // The list's own `animate:flip` moves the rest.
    const cards = live.flatMap((u) => list.querySelector<HTMLElement>(`[data-uid="${u}"]`) ?? []);
    void slideAway(cards, list.closest<HTMLElement>('.stack'), () => {
      app.removeSteps(live);
      app.picked = [];
    }, false);
  }
  function duplicate() {
    app.duplicateSteps(live);
  }
  /** One group of the user's, selected whole: the bar offers Ungroup. */
  const whole = $derived(app.groupOfAll(live));
  const groupable = $derived(app.canGroup(live));
  function group() {
    if (whole) app.ungroup(whole.id);
    else app.groupSteps(live);
  }

  // Smush (0.10.0): a menu, since a smush is always through a point. The
  // lowest selected jam is the point (with the rest of its group).
  const through = $derived(app.smushThrough(live));
  const throughName = $derived(through ? app.stepName(app.recipe.steps[through - 1]) : '');
  const kept = $derived(!!app.recipe.smush?.jams.length);

  // ---------------------------------------------------------------------
  // Dragging (rx-ui's dragrows): hold a row, or its grip at once.

  let list: HTMLOListElement;
  let drag = $state.raw<Dragging | null>(null);
  /** The groups as the drag began. */
  let was: AnyGroup[] = [];

  const rows = dragRows<StepState>({
    steps: () => app.recipe.steps,
    locked: (id) => !app.jamGroup(id),
    onlift: () => (was = [...(app.recipe.groups ?? [])]),
    onstate: (s) => (drag = s),
    show: (steps) => app.arrange(steps, was, false),
    drop: (steps, join) => {
      // One undo step, the new group's with it.
      app.arrange(steps, was, !join);
      if (join) app.groupSteps(join);
    },
    label: (over) => {
      if (over.kind === 'group') return `Add to ${app.jamGroup(over.id)?.name}`;
      const s = app.step(over.id);
      return s ? `Group with ${name(s)}` : '';
    },
    bars: () => ({ above: list.closest('.stack')?.querySelector('.head'), below: list.nextElementSibling }),
  });

  const lifted = (kind: 'step' | 'group', id: string) => drag?.kind === kind && drag.id === id;
  const over = (kind: 'step' | 'group', id: string) => drag?.over?.kind === kind && drag.over.id === id;

  const name = (s: StepState) => app.stepName(s);
</script>

{#snippet row(step: StepState)}
  {@const Icon = iconFor(step.effect)}
  <div
    class="row"
    class:off={!step.enabled}
    class:sel={isSel(step.uid)}
    data-uid={step.uid}
  >
    <button class="pick" onclick={() => toggle(step.uid)} role="checkbox" aria-checked={isSel(step.uid)} aria-label="Select {name(step)}">
      {#if isSel(step.uid)}<CircleCheck size={22} strokeWidth={1.75} />{:else}<Circle size={22} strokeWidth={1.5} />{/if}
    </button>
    {#if renaming === step.uid}
      <form class="what rename-field" onsubmit={(e) => (e.preventDefault(), finishRename(true))}>
        <Icon size={17} strokeWidth={1.75} />
        <span class="names">
          <input
            class="serif"
            bind:value={draft}
            {@attach focusIn}
            maxlength={MAX_JAM_NAME}
            placeholder={app.effectLabel(step)}
            aria-label="Name for {app.effectLabel(step)}"
            autocomplete="off"
            spellcheck="false"
            onblur={() => finishRename(true)}
            onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), e.preventDefault(), finishRename(false))}
          />
        </span>
      </form>
    {:else}
      <button class="what" onclick={() => toggle(step.uid)} tabindex="-1">
        <Icon size={17} strokeWidth={1.75} />
        <span class="names">
          {#if step.name}
            <span class="serif own">{step.name}</span>
            <span class="effect">{app.effectLabel(step)}</span>
          {:else}
            <span class="serif">{step.effect}{#if app.stepNumber(step)}<span class="num">-{app.stepNumber(step)}</span>{/if}</span>
          {/if}
        </span>
        {#if !step.enabled}<span class="dim tag">off</span>{/if}
      </button>
      <!-- Beside the name (Phil, 2026-12-11), not out by the grip. -->
      {#if isSel(step.uid)}
        <button class="icon rename" onclick={() => startRename(step)} title="Rename" aria-label="Rename {name(step)}">
          <Pencil size={16} strokeWidth={1.75} />
        </button>
      {/if}
      <!-- The rest of the row selects too, as the name does. -->
      <button class="fill" onclick={() => toggle(step.uid)} tabindex="-1" aria-hidden="true"></button>
    {/if}
    <span
      class="grip"
      role="button"
      tabindex="-1"
      aria-label="Drag {name(step)}"
    >
      <GripVertical size={20} strokeWidth={1.75} />
    </span>
  </div>
{/snippet}

<ol class="edit" bind:this={list} class:dragging={!!drag} {@attach rows}>
  {#each blocks as b (b.kind === 'step' ? b.step.uid : b.group.id)}
    <li
      animate:flip={{ duration: lifted(b.kind, b.kind === 'step' ? b.step.uid : b.group.id) ? 0 : 160 }}
      data-drag={b.kind === 'step' ? `step:${b.step.uid}` : `group:${b.group.id}`}
      class={b.kind === 'group' ? 'group' : 'loose'}
      class:drag-gap={lifted(b.kind, b.kind === 'step' ? b.step.uid : b.group.id)}
      class:drag-over={over(b.kind, b.kind === 'step' ? b.step.uid : b.group.id)}
    >
      {#if b.kind === 'step'}
        {@render row(b.step)}
      {:else}
        {@const uids = b.steps.map((s) => s.step.uid)}
        {@const g = b.group}
        {@const label = isPreset(g) ? `the group ${g.preset}` : g.name}
        <div class="ghead">
          <button class="pick" onclick={() => toggleGroup(uids)} role="checkbox" aria-checked={uids.every(isSel)} aria-label="Select {label}">
            {#if uids.every(isSel)}<CircleCheck size={22} strokeWidth={1.75} />{:else}<Circle size={22} strokeWidth={1.5} />{/if}
          </button>
          {#if isPreset(g)}
            <span class="from">From setlist</span>
            <span class="serif pname">{g.preset}</span>
          {:else if renamingGroup === g.id}
            <form class="rename-field gname" onsubmit={(e) => (e.preventDefault(), finishRename(true))}>
              <input
                class="serif"
                bind:value={draft}
                {@attach focusIn}
                maxlength={MAX_JAM_NAME}
                aria-label="Name for {g.name}"
                autocomplete="off"
                spellcheck="false"
                onblur={() => finishRename(true)}
                onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), e.preventDefault(), finishRename(false))}
              />
            </form>
          {:else}
            <!-- A group of the user's (0.10.0): its name, how many jams. -->
            <button class="what gname" onclick={() => toggleGroup(uids)} tabindex="-1">
              <span class="serif pname">{numbered(g.name)[0]}{#if numbered(g.name)[1]}<span class="num">{numbered(g.name)[1]}</span>{/if}</span>
              <span class="from">{uids.length} {uids.length === 1 ? 'jam' : 'jams'}{g.off ? ', off' : ''}</span>
            </button>
            {#if uids.every(isSel)}
              <button class="icon rename" onclick={() => startGroupRename(g.id)} title="Rename" aria-label="Rename {g.name}">
                <Pencil size={16} strokeWidth={1.75} />
              </button>
            {/if}
            <button class="fill" onclick={() => toggleGroup(uids)} tabindex="-1" aria-hidden="true"></button>
          {/if}
          <span
            class="grip"
            role="button"
            tabindex="-1"
            aria-label="Drag {label}"
          >
            <GripVertical size={20} strokeWidth={1.75} />
          </span>
        </div>
        <ol class="inner">
          {#each b.steps as s (s.step.uid)}
            <li animate:flip={{ duration: lifted('step', s.step.uid) ? 0 : 160 }} data-drag="step:{s.step.uid}" class:drag-gap={lifted('step', s.step.uid)}>{@render row(s.step)}</li>
          {/each}
        </ol>
      {/if}
    </li>
  {/each}
</ol>

<!-- The bar at the foot, the family's (rx-ui). -->
<EditBar
  noun={JAM}
  total={app.recipe.steps.length}
  selected={live.length}
  onselectall={selectAll}
  whole={!!whole}
  {groupable}
  ongroup={group}
  cansmush={!!app.doc}
  smushing={app.smushing}
  {through}
  {throughName}
  {kept}
  onsmush={(n) => void app.smush(n)}
  onunsmush={() => app.unsmush()}
  ondone={() => app.stopEditingSteps()}
  onduplicate={duplicate}
  duplicateNote="(new seeds)"
  onremove={remove}
  {tip}
/>

<style>
  .edit {
    list-style: none;
    margin: 0;
    padding: 0;
    position: relative; /* rows measure their offsetTop against it */
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .edit.dragging {
    user-select: none;
    -webkit-user-select: none;
  }

  .inner {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: 12px;
    min-height: 48px;
    padding: 0 4px;
    transition:
      box-shadow 0.22s var(--ease-out, cubic-bezier(0.32, 0.72, 0, 1)),
      transform 0.22s var(--ease-out, cubic-bezier(0.32, 0.72, 0, 1));
  }

  /* Selected: a green ring inside the edge, and the row sinks a little,
     as iOS does when it picks up an item. Neither changes the layout. */
  .row.sel {
    box-shadow:
      inset 0 0 0 2.5px var(--accent),
      var(--raised-low);
    transform: scale(0.975);
  }

  .row.off .what {
    opacity: 0.5;
  }

  .pick {
    flex: none;
    background: none;
    padding: 0 6px;
    min-height: 44px;
    color: var(--accent);
  }

  .what {
    flex: 0 1 auto;
    min-width: 0;
    justify-content: flex-start;
    gap: 8px;
    background: none;
    padding: 0 4px;
    min-height: 44px;
    font-weight: 400;
  }

  .what :global(svg) {
    color: var(--accent);
    flex: none;
  }

  .what .serif {
    font-size: 1rem;
  }

  /* The name, and under it, when the jam has its own (D-82), the effect's. */
  .names {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
    flex: 0 1 auto;
  }

  .names .own {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .effect {
    font-size: 0.75rem;
    color: var(--fg-dim);
    font-variant-numeric: lining-nums tabular-nums;
    line-height: 1.2;
  }

  /* A form, not a button, so it needs the row layout spelled out. */
  .rename-field {
    display: flex;
    align-items: center;
    padding: 0 4px;
  }

  .rename-field .names {
    flex: 1;
    gap: 2px;
  }

  /* No outline while typing (Phil, 2026-11-27): the well alone says it is
     a field. The effect's name is hidden until the name is kept. */
  .rename-field input,
  .rename-field input:focus,
  .rename-field input:focus-visible {
    width: 100%;
    min-height: 30px;
    padding: 2px 8px;
    /* 16px, not 1rem (15px): iOS zooms into a field with smaller text and
       stays zoomed (app.css sets this for fields, but this rule outranks it). */
    font-size: 16px;
    border: none;
    border-radius: 8px;
    outline: none;
    box-shadow: var(--field);
  }

  .rename {
    flex: none;
    min-width: 32px;
  }

  /* Inside the name now, not after it, so no gap to undo. */
  .names .num {
    margin-left: 0;
    font-family: var(--font);
  }

  .num {
    font-variant-numeric: lining-nums tabular-nums;
    font-size: 0.9rem;
  }

  .tag {
    font-size: 0.75rem;
  }

  /* The grip takes the touch for itself, so dragging it never scrolls. */
  .grip {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    min-height: 44px;
    color: var(--fg-dim);
    touch-action: none;
    cursor: grab;
  }

  .group {
    background: var(--fill);
    border-radius: calc(var(--radius-lg) + 4px);
    padding: 2px 6px 6px;
  }

  .ghead {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .from {
    flex: none;
    font-size: 0.72rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  .pname {
    line-height: 1.4;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The empty part of a row: selects, as the name does. */
  .fill {
    flex: 1;
    align-self: stretch;
    min-width: 8px;
    padding: 0;
    background: none;
  }

  .fill:hover:not(:disabled) {
    background: none;
  }

  /* A group of the user's: its name where a preset's "From setlist" is. */
  .gname {
    flex: 0 1 auto;
    min-width: 0;
    gap: 8px;
  }

  form.gname {
    flex: 1;
  }

  /* Held rows lift: no text selection or system menu. */
  .row {
    -webkit-user-select: none;
    user-select: none;
    -webkit-touch-callout: none;
  }
</style>
