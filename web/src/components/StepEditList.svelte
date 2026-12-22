<script lang="ts">
  // Edit mode for the step stack (SPEC 9.5, Phase 5a), as in iOS Mail or
  // Reminders: every step on one line, a circle to select it on the left,
  // a grip to drag it on the right. Selected steps can be duplicated or
  // removed together. A preset group keeps its panel and has a grip of its
  // own, so it drags as a block; its steps drag only inside it.
  //
  // The step held to start Edit mode comes in selected: its row draws a
  // green ring inside its edge and sinks a little to make room for it, as
  // every selected row does (Phil, 2026-11-25). Rows keep their size.
  //
  // Holding a row (anywhere but its grip) leaves Edit mode, as holding a
  // card started it. The bar at the bottom: select all, Group (Ungroup
  // with one group of the user's selected), then Done, duplicate and
  // remove as icons; holding one shows its name. The count of selected
  // jams is in the pane's header (0.10.0), where the dice used to leave
  // room for it.
  //
  // Dragging reuses the arrow buttons' moves (app.moveStep / moveGroup),
  // so it obeys the same rules about groups. The row swaps with its
  // neighbour once the finger passes the neighbour's middle; measuring
  // against the neighbour (not the row) keeps a tall group from making the
  // row bounce back and forth. animate:flip slides the rows into place.
  import { flip } from 'svelte/animate';
  import GripVertical from '@lucide/svelte/icons/grip-vertical';
  import Circle from '@lucide/svelte/icons/circle';
  import Square from '@lucide/svelte/icons/square';
  import SquareCheck from '@lucide/svelte/icons/square-check';
  import SquareMinus from '@lucide/svelte/icons/square-minus';
  import Group from '@lucide/svelte/icons/group';
  import Ungroup from '@lucide/svelte/icons/ungroup';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Check from '@lucide/svelte/icons/check';
  import Copy from '@lucide/svelte/icons/copy';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Pencil from '@lucide/svelte/icons/pencil';
  import FoldVertical from '@lucide/svelte/icons/fold-vertical';
  import UnfoldVertical from '@lucide/svelte/icons/unfold-vertical';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import SmushedCard from './SmushedCard.svelte';
  import { app, MAX_JAM_NAME } from '../lib/app.svelte';
  import { blocksOf, isPreset, numbered } from '../lib/groups';
  import { iconFor } from '../lib/icons';
  import { hold, tip } from '../lib/hold';
  import type { StepState } from '../lib/types';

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
    app.removeSteps(live);
    app.picked = [];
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
  let smushMenu = $state(false);
  const through = $derived(app.smushThrough(live));
  const throughName = $derived(through ? app.stepName(app.recipe.steps[through - 1]) : '');
  const kept = $derived(!!app.recipe.smush?.jams.length);
  function smushPick(n: number) {
    smushMenu = false;
    void app.smush(n);
  }
  function unsmushPick() {
    smushMenu = false;
    app.unsmush();
  }

  // ---------------------------------------------------------------------
  // Dragging

  let list: HTMLOListElement;
  let drag = $state<{ kind: 'step' | 'group'; id: string; y: number; moved: boolean } | null>(null);
  let raf = 0;

  // The finger is followed on window, not on the grip: when a row swaps,
  // its element moves in the DOM, and a moved element loses its pointer
  // capture, so the grip would never hear the finger lift and the drag
  // would carry on by itself.
  let pointer = -1;

  function grab(e: PointerEvent, kind: 'step' | 'group', id: string) {
    e.preventDefault();
    release();
    pointer = e.pointerId;
    drag = { kind, id, y: e.clientY, moved: false };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', release);
    window.addEventListener('pointercancel', release);
    raf = requestAnimationFrame(tick);
  }

  function move(e: PointerEvent) {
    if (drag && e.pointerId === pointer) drag.y = e.clientY;
  }

  function release(e?: PointerEvent) {
    if (e && e.pointerId !== pointer) return;
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', release);
    window.removeEventListener('pointercancel', release);
    cancelAnimationFrame(raf);
    if (drag?.moved) app.commit();
    drag = null;
  }

  /** The element that moves: a row, or a group's panel. */
  const dragged = () => (drag ? list.querySelector<HTMLElement>(`[data-drag="${drag.kind}:${drag.id}"]`) : null);

  // Each frame: scroll near the edges, then swap past a neighbour whose
  // middle the finger has crossed.
  function tick() {
    if (!drag) return;
    const box = list.closest<HTMLElement>('.stack');
    if (box) {
      const r = box.getBoundingClientRect();
      const edge = 56;
      if (drag.y < r.top + edge) box.scrollTop -= Math.ceil((r.top + edge - drag.y) / 6);
      else if (drag.y > r.bottom - edge) box.scrollTop += Math.ceil((drag.y - (r.bottom - edge)) / 6);
    }
    const el = dragged();
    if (el) {
      // Layout positions (offsetTop), not on-screen ones: flip's transforms
      // move rows on screen while they slide.
      const y = drag.y - list.getBoundingClientRect().top;
      const mid = (n: Element | null) => (n instanceof HTMLElement ? n.offsetTop + n.offsetHeight / 2 : null);
      const above = mid(el.previousElementSibling);
      const below = mid(el.nextElementSibling);
      const by = above !== null && y < above ? -1 : below !== null && y > below ? 1 : 0;
      if (by) {
        const ok = drag.kind === 'step' ? app.moveStep(drag.id, by, false) : app.moveGroup(drag.id, by, false);
        if (ok) drag.moved = true;
      }
    }
    raf = requestAnimationFrame(tick);
  }

  const name = (s: StepState) => app.stepName(s);

  // Leaving Edit mode mid-drag: stop listening and keep what moved.
  $effect(() => () => release());
</script>

{#snippet row(step: StepState)}
  {@const Icon = iconFor(step.effect)}
  <div
    class="row"
    class:off={!step.enabled}
    class:sel={isSel(step.uid)}
    class:lifted={drag?.kind === 'step' && drag.id === step.uid}
    data-uid={step.uid}
    {@attach hold(() => app.stopEditingSteps(), { ignore: '.grip, .rename, .rename-field' })}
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
      onpointerdown={(e) => grab(e, 'step', step.uid)}
    >
      <GripVertical size={20} strokeWidth={1.75} />
    </span>
  </div>
{/snippet}

{#if app.recipe.smush}<SmushedCard compact />{/if}
<ol class="edit" bind:this={list} class:dragging={!!drag}>
  {#each blocks as b (b.kind === 'step' ? b.step.uid : b.group.id)}
    <li
      animate:flip={{ duration: 160 }}
      data-drag={b.kind === 'step' ? `step:${b.step.uid}` : `group:${b.group.id}`}
      class={b.kind === 'group' ? 'group' : 'loose'}
      class:lifted={b.kind === 'group' && drag?.kind === 'group' && drag.id === b.group.id}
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
              <span class="from">{uids.length} jams{g.off ? ', off' : ''}</span>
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
            onpointerdown={(e) => grab(e, 'group', g.id)}
          >
            <GripVertical size={20} strokeWidth={1.75} />
          </span>
        </div>
        <ol class="inner">
          {#each b.steps as s (s.step.uid)}
            <li animate:flip={{ duration: 160 }} data-drag="step:{s.step.uid}">{@render row(s.step)}</li>
          {/each}
        </ol>
      {/if}
    </li>
  {/each}
</ol>

<div class="bar" role="toolbar" aria-label="Selected jams">
  <button
    class="icon"
    {@attach tip}
    onclick={selectAll}
    disabled={!app.recipe.steps.length}
    role="checkbox"
    aria-checked={allSelected ? 'true' : live.length ? 'mixed' : 'false'}
    title={allSelected ? 'Select none' : 'Select all'}
    aria-label={allSelected ? 'Select none' : 'Select all'}
  >
    {#if allSelected}
      <SquareCheck size={22} strokeWidth={1.75} />
    {:else if live.length}
      <SquareMinus size={22} strokeWidth={1.75} />
    {:else}
      <Square size={22} strokeWidth={1.75} />
    {/if}
  </button>
  <!-- Group the selected jams, or with one group of the user's selected
       whole, ungroup it (0.10.0). -->
  <button
    class="button act"
    onclick={group}
    disabled={!whole && !groupable}
    title={whole ? 'Keep the jams, drop the group' : 'Group the selected jams: one switch, one blend'}
  >
    {#if whole}<Ungroup size={17} strokeWidth={1.75} /> Ungroup{:else}<Group size={17} strokeWidth={1.75} /> Group{/if}
  </button>
  <!-- Smush through the selection, all of it, or back (0.10.0). -->
  <div class="smush">
    <button
      class="button act"
      onclick={() => (smushMenu = !smushMenu)}
      disabled={!app.doc || (!app.recipe.steps.length && !kept)}
      aria-haspopup="menu"
      aria-expanded={smushMenu}
      title="Press jams into one picture, so only the jams below re-render"
    >
      <FoldVertical size={17} strokeWidth={1.75} /> Smush <ChevronDown size={15} strokeWidth={1.75} />
    </button>
    {#if smushMenu}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="scrim" onclick={() => (smushMenu = false)}></div>
      <div class="menu" role="menu" aria-label="Smush">
        <button role="menuitem" onclick={() => smushPick(through)} disabled={!through}>
          <FoldVertical size={18} strokeWidth={1.75} />
          <span class="mtext">
            {#if through}<span>Smush through <span class="serif">{throughName}</span></span>
              <span class="dim">{through === 1 ? 'the first jam' : `the first ${through} jams`}</span>
            {:else}<span>Smush through here</span><span class="dim">select a jam: it and every jam above</span>{/if}
          </span>
        </button>
        <button role="menuitem" onclick={() => smushPick(app.recipe.steps.length)} disabled={!app.recipe.steps.length}>
          <FoldVertical size={18} strokeWidth={1.75} />
          <span class="mtext"><span>Smush all</span><span class="dim">{app.recipe.steps.length} jams</span></span>
        </button>
        {#if kept}
          <button role="menuitem" onclick={unsmushPick}>
            <UnfoldVertical size={18} strokeWidth={1.75} />
            <span class="mtext"><span>Unsmush</span><span class="dim">the kept jams back on top</span></span>
          </button>
        {/if}
      </div>
    {/if}
  </div>
  <span class="grow"></span>
  <!-- Done at the foot too, beside the thumb (Phil, 2026-11-27, D-81). -->
  <button class="button primary done" {@attach tip} onclick={() => app.stopEditingSteps()} title="Done: back to the cards" aria-label="Done">
    <Check size={20} strokeWidth={2} />
  </button>
  <button class="icon" {@attach tip} onclick={duplicate} disabled={!live.length} title="Duplicate the selected jams (new seeds)" aria-label="Duplicate the selected jams">
    <Copy size={19} strokeWidth={1.75} />
  </button>
  <button class="icon danger" {@attach tip} onclick={remove} disabled={!live.length} title="Remove the selected jams (undo brings them back)" aria-label="Remove the selected jams">
    <Trash2 size={19} strokeWidth={1.75} />
  </button>
</div>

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

  .row.lifted,
  .group.lifted {
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.18);
    transform: scale(1.02);
    position: relative;
    z-index: 1;
  }

  /* Picked up while selected: keep the ring. */
  .row.sel.lifted {
    box-shadow:
      inset 0 0 0 2.5px var(--accent),
      0 6px 18px rgb(0 0 0 / 0.18);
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
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bar {
    position: sticky;
    bottom: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 4px calc(8px + env(safe-area-inset-bottom));
    margin-top: auto;
    --under: var(--bg);
    background: var(--bg);
    border-top: var(--hairline);
    z-index: 2;
  }

  .grow {
    flex: 1;
  }

  /* Group and Ungroup: a word, not only an icon. */
  .act {
    gap: 6px;
    min-height: 40px;
    padding: 4px 12px;
    color: var(--accent);
    font-size: 0.9rem;
  }

  /* Done, the same green key as at the top (StepStack). */
  .done {
    flex: none;
    min-height: 40px;
    padding: 4px 12px;
    margin-right: 4px;
  }

  .smush {
    position: relative;
    display: flex;
  }

  .smush .act {
    gap: 4px;
    padding-right: 8px;
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 3;
  }

  /* Opens upward from the bar, as a popover. */
  .menu {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    z-index: 4;
    width: min(290px, calc(100vw - 32px));
    padding: 6px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--card) 97%, transparent);
    backdrop-filter: saturate(180%) blur(22px);
    box-shadow: var(--raised);
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .menu button {
    justify-content: flex-start;
    gap: 10px;
    padding: 8px 10px;
    background: none;
    color: var(--accent);
    font-weight: 400;
    text-align: left;
  }

  .menu button:disabled {
    color: var(--fg-dim);
  }

  .mtext {
    display: flex;
    flex-direction: column;
    min-width: 0;
    color: var(--fg);
  }

  .mtext .dim {
    font-size: 0.8rem;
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

  /* Held rows leave Edit mode: no text selection or system menu. */
  .row {
    -webkit-user-select: none;
    user-select: none;
    -webkit-touch-callout: none;
  }
</style>
