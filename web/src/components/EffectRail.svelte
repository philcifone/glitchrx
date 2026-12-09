<script lang="ts">
  // The effect rail (D-87). On a desktop, adding a jam starts from a slim
  // column at the window's right edge: the phone's groups column, kept
  // out because there is room (Phil, 2026-11-28). A group opens a menu
  // beside it, over the jams, with each effect's icon, name and what it
  // does; the screen dims behind it. Picking one adds the jam; shift-click
  // adds and keeps the menu open, to add several. Arrow keys move through
  // the menu, and Escape (or a click outside) closes it. Phones have the
  // add tab instead (EdgeTab, D-86).
  import { tick } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { groupIconFor, iconFor } from '../lib/icons';
  import { groupEffects } from '../lib/palette';
  import { menuTop } from '../lib/rail';

  let {
    away,
    onpick,
  }: {
    /** Not now: Edit mode, where the palette steps aside (D-81). */
    away: boolean;
    onpick: (effect: string) => void;
  } = $props();

  const groups = $derived(groupEffects(app.effects));
  /** Stepped aside: Edit mode, or full view (its column shrinks away). */
  const hidden = $derived(away || app.fullView);

  /** The group whose menu is open. */
  let picked = $state<string | null>(null);
  /** The group the menu lists: kept while the menu fades away. */
  let listed = $state<string | null>(null);
  const listedGroup = $derived(groups.find((g) => g.id === listed));

  let rail = $state<HTMLElement>();
  let menu = $state<HTMLElement>();
  /** The menu's top, in the rail's pixels. */
  let top = $state(8);
  /** Moving from one group to another: the menu glides; opening, it does not. */
  let glide = $state(false);

  $effect(() => {
    if (hidden) picked = null;
  });

  /** The summaries mark setting names `like this`; plain here. */
  const plain = (s: string) => s.replaceAll('`', '');

  /** Open a group's menu beside it (or close it: null). */
  async function pick(id: string | null, byKey = false) {
    glide = picked !== null && id !== null;
    picked = id;
    if (!id) return;
    listed = id;
    await tick();
    const item = rail?.querySelector<HTMLElement>(`[data-group="${id}"]`);
    const first = menu?.querySelector<HTMLElement>('[role="menuitem"]');
    if (item && menu && rail) {
      // offsetTop counts from the top of the groups' content; take off
      // how far the column is scrolled to get the rail's pixels.
      const scrolled = item.parentElement?.scrollTop ?? 0;
      top = menuTop(item.offsetTop - scrolled, first?.offsetTop ?? 0, menu.offsetHeight, rail.clientHeight);
    }
    if (byKey) first?.focus();
  }

  /** Close the menu; from the keyboard, back to the group it came from. */
  function close(refocus = false) {
    const was = picked;
    picked = null;
    if (refocus && was) rail?.querySelector<HTMLElement>(`[data-group="${was}"]`)?.focus();
  }

  function choose(e: MouseEvent, effect: string) {
    onpick(effect);
    if (!e.shiftKey) close();
  }

  /** Up and down move through the effects, wrapping at the ends. */
  function keys(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const rows = [...(menu?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
    if (!rows.length) return;
    const i = rows.indexOf(document.activeElement as HTMLElement);
    const step = e.key === 'ArrowDown' ? 1 : -1;
    rows[(i + step + rows.length) % rows.length]?.focus();
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && picked) {
      e.preventDefault();
      close(true);
    }
  }}
/>

<nav class="rail" class:hidden class:picked={picked !== null} aria-label="Add a jam" bind:this={rail}>
  <!-- Dims the screen behind the menu; a click on it closes the menu. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => close()}></div>

  <div class="groups" inert={hidden}>
    <div class="section-label title" aria-hidden="true">Type</div>
    {#each groups as g (g.id)}
      {@const Icon = groupIconFor(g.id)}
      <button
        class="it"
        class:on={picked === g.id}
        data-group={g.id}
        aria-haspopup="menu"
        aria-expanded={picked === g.id}
        title="{g.label}: {g.about}"
        onclick={(e) => pick(picked === g.id ? null : g.id, e.detail === 0)}
      >
        <Icon size={22} strokeWidth={1.75} />
        <span>{g.label}</span>
      </button>
    {/each}
  </div>

  <div
    class="menu"
    class:glide
    role="menu"
    tabindex="-1"
    aria-label="{listedGroup?.label ?? ''} effects"
    style:top="{top}px"
    inert={picked === null}
    onkeydown={keys}
    bind:this={menu}
  >
    {#if listedGroup}
      <h3 class="section-label">Effect</h3>
      {#key listed}
        <div class="list">
          {#each listedGroup.effects as e (e.id)}
            {@const Icon = iconFor(e.id)}
            <button
              class="row"
              role="menuitem"
              onclick={(ev) => choose(ev, e.id)}
              disabled={!app.config}
              title={e.group === 'pixel' || e.group === 'adjust' ? plain(e.summary) : `${plain(e.summary)} (Audacity: ${e.audacity})`}
            >
              <Icon size={20} strokeWidth={1.75} />
              <span class="nm">{e.id}</span>
              <span class="sm">{plain(e.summary)}</span>
            </button>
          {/each}
        </div>
      {/key}
    {/if}
  </div>
</nav>

<style>
  /* Its own stacking layer, above the panel and the bars, so the menu can
     lie over the jams and the scrim over everything. */
  .rail {
    --ease-out: cubic-bezier(0.32, 0.72, 0, 1);
    --ease-in: cubic-bezier(0.4, 0, 0.9, 0.6);
    grid-area: rail;
    position: relative;
    z-index: 5;
    min-width: 0;
    min-height: 0;
  }

  @media (max-width: 760px) {
    .rail {
      display: none;
    }
  }

  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0);
    pointer-events: none;
    transition: background 0.25s ease;
  }

  .picked .scrim {
    background: rgb(0 0 0 / 0.14);
    pointer-events: auto;
  }

  /* The groups, above the scrim: the rail itself never dims. */
  .groups {
    position: relative;
    z-index: 1;
    height: 100%;
    /* Across: hidden, as in full view its column shrinks to nothing. Down:
       it scrolls when the window is too short for every group (a laptop),
       without a bar, which would crowd a column this narrow. */
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    padding: 10px 7px;
    border-left: var(--hairline);
    background: var(--bg);
    display: flex;
    flex-direction: column;
    gap: 2px;
    transition: opacity 0.2s ease;
  }

  /* The column's title, as on the phone's add tab (Phil, 2026-11-28). */
  .title {
    flex: none;
    padding: 2px 0 4px;
    text-align: center;
    font-size: 0.62rem;
  }

  .hidden .groups {
    opacity: 0;
  }

  .it {
    flex: none;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    padding: 9px 2px 7px;
    border-radius: 13px;
    background: none;
    font-size: 0.68rem;
    font-weight: 400;
    line-height: 1.1;
    color: var(--fg);
    transition:
      opacity 0.2s ease,
      background 0.15s ease;
  }

  .it :global(svg) {
    color: var(--accent);
  }

  .it:hover:not(:disabled) {
    background: var(--fill);
  }

  .it:active:not(:disabled) {
    opacity: 1;
    background: var(--fill-strong);
  }

  /* The group open: tinted; the others fade back (less so under the pointer). */
  .it.on,
  .it.on:hover:not(:disabled) {
    background: var(--accent-soft);
  }

  .picked .it:not(.on) {
    opacity: 0.38;
  }

  .picked .it:not(.on):hover {
    opacity: 0.75;
  }

  /* -- The menu ------------------------------------------------------------- */

  .menu {
    position: absolute;
    right: calc(100% + 8px);
    z-index: 2;
    width: 268px;
    max-height: calc(100% - 16px);
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    padding: 6px;
    border-radius: 16px;
    /* Nearly solid: the jams' text under it must not show through where
       a browser skips the blur. */
    background: color-mix(in srgb, var(--card) 97%, transparent);
    backdrop-filter: saturate(180%) blur(22px);
    box-shadow:
      0 2px 6px rgb(0 0 0 / 0.12),
      0 12px 32px rgb(0 0 0 / 0.2);
    outline: none;
    opacity: 0;
    transform: translateX(10px);
    pointer-events: none;
    transition:
      opacity 0.14s ease,
      transform 0.16s var(--ease-in);
  }

  .picked .menu {
    opacity: 1;
    transform: none;
    pointer-events: auto;
    transition:
      opacity 0.18s ease,
      transform 0.3s var(--ease-out);
  }

  .picked .menu.glide {
    transition:
      opacity 0.18s ease,
      transform 0.3s var(--ease-out),
      top 0.26s var(--ease-out);
  }

  .menu h3 {
    margin: 0;
    padding: 6px 8px;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 1px;
    /* Another group: its list fades in where the last one was. */
    animation: swap 0.16s ease;
  }

  @keyframes swap {
    from {
      opacity: 0;
    }
  }

  .row {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr);
    column-gap: 10px;
    align-items: start;
    justify-content: stretch;
    min-height: 0;
    padding: 8px 10px;
    border-radius: 10px;
    background: none;
    text-align: left;
    font-weight: 400;
    color: var(--fg);
  }

  .row :global(svg) {
    grid-row: span 2;
    margin-top: 1px;
    color: var(--accent);
  }

  /* The effect's name in the heading face, as on its jam card (Phil,
     2026-12-07, as photoRx's rail); the line under it and the group names
     stay in Outfit. The rail is desktops only. */
  .nm {
    font-family: var(--font-head);
    font-size: 0.95rem;
    font-weight: 400;
  }

  .sm {
    font-size: 0.75rem;
    line-height: 1.3;
    color: var(--fg-dim);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .row:hover:not(:disabled),
  .row:focus-visible {
    background: var(--fill);
  }

  .row:active:not(:disabled) {
    opacity: 1;
    background: var(--fill-strong);
  }

  .row:focus-visible,
  .it:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  @media (prefers-reduced-motion: reduce) {
    .rail :global(*) {
      transition-duration: 0.01ms !important;
      animation: none !important;
    }
  }
</style>
