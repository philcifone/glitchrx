<script lang="ts">
  // The smush line (0.10.0): a smush is a point in the list, so it is
  // drawn as one, a thin green line with a handle above the first jam
  // (under the smushed card, when there is one). Dragging it down presses
  // the jams it passes, and letting go asks with the smush sheet; dragging
  // it up past the smushed card unsmushes, when the jams were kept. A tap
  // on the handle opens a menu instead (Smush through a jam, Smush all,
  // Unsmush): a long drag down a phone's list is awkward.
  //
  // A jam (or a group, whole) counts as passed once the line is below its
  // middle. While dragging, the list scrolls when the finger nears the
  // bottom or top of the pane.
  import FoldVertical from '@lucide/svelte/icons/fold-vertical';
  import UnfoldVertical from '@lucide/svelte/icons/unfold-vertical';
  import GripHorizontal from '@lucide/svelte/icons/grip-horizontal';
  import { app } from '../lib/app.svelte';
  import { blocksOf } from '../lib/groups';

  let { list }: { list: HTMLOListElement | undefined } = $props();

  const blocks = $derived(blocksOf(app.recipe.steps, app.recipe.groups));
  /** Jams through the end of each block: what a smush through it takes. */
  const ends = $derived.by(() => {
    let n = 0;
    return blocks.map((b) => (n += b.kind === 'step' ? 1 : b.steps.length));
  });
  /** The name of the last jam of each block. */
  const names = $derived(ends.map((n) => app.stepName(app.recipe.steps[n - 1])));
  const kept = $derived(!!app.recipe.smush?.jams.length);

  let home = $state<HTMLDivElement>();
  let drag = $state<{ id: number; y0: number; y: number; moved: boolean } | null>(null);
  /** Blocks the line has passed (down), or -1: past the smushed card (up). */
  let passed = $state(0);
  let menu = $state(false);
  let raf = 0;

  /** Where the line is drawn: the finger's way from where it started. */
  const offset = $derived(drag ? drag.y - drag.y0 : 0);

  function children(): HTMLElement[] {
    return list ? ([...list.children] as HTMLElement[]).filter((c) => !c.classList.contains('none')) : [];
  }

  /** The pane that scrolls. */
  function pane(): HTMLElement | null {
    return home?.closest<HTMLElement>('.stack') ?? null;
  }

  function grab(e: PointerEvent) {
    if (!app.doc) return;
    e.preventDefault();
    menu = false;
    drag = { id: e.pointerId, y0: e.clientY, y: e.clientY, moved: false };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', release);
    window.addEventListener('pointercancel', cancel);
    raf = requestAnimationFrame(tick);
  }

  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    drag.y = e.clientY;
    if (Math.abs(drag.y - drag.y0) > 6) drag.moved = true;
  }

  // Each frame: scroll near the pane's edges (which moves the line's
  // home, so the start point moves with it), then see what is passed.
  let lastHome = 0;
  function tick() {
    if (!drag) return;
    const p = pane();
    if (!home) return;
    const box = home.getBoundingClientRect();
    // The line runs through the middle of its row.
    const top = box.top + box.height / 2;
    if (lastHome) drag.y0 += top - lastHome;
    if (p) {
      const r = p.getBoundingClientRect();
      if (drag.y > r.bottom - 56) p.scrollTop += 10;
      else if (drag.y < r.top + 56) p.scrollTop -= 10;
    }
    lastHome = top + (home.getBoundingClientRect().top - box.top);
    const line = top + (drag.y - drag.y0);
    if (drag.y - drag.y0 < -40 && kept) passed = -1;
    else {
      let n = 0;
      for (const c of children()) {
        const r = c.getBoundingClientRect();
        if (line > r.top + r.height / 2) n++;
        else break;
      }
      passed = n;
    }
    press();
    raf = requestAnimationFrame(tick);
  }

  /** The passed cards draw pressed: lower and dimmer, as if squeezed. */
  function press() {
    children().forEach((c, i) => {
      const on = drag?.moved && passed > 0 && i < passed;
      c.style.transition = 'transform 0.15s ease, opacity 0.15s ease';
      c.style.transform = on ? 'scale(0.97)' : '';
      c.style.opacity = on ? '0.45' : '';
    });
  }

  function stop() {
    cancelAnimationFrame(raf);
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', release);
    window.removeEventListener('pointercancel', cancel);
    lastHome = 0;
    const was = drag;
    drag = null;
    press();
    for (const c of children()) c.style.transition = '';
    return was;
  }

  function release(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const was = stop();
    if (!was?.moved) {
      menu = !menu;
    } else if (passed === -1) {
      app.unsmush();
    } else if (passed > 0) {
      void app.smush(ends[passed - 1]);
    }
    passed = 0;
  }

  function cancel() {
    stop();
    passed = 0;
  }

  function pick(through: number) {
    menu = false;
    void app.smush(through);
  }

  /** What letting go now does, said on the handle. */
  const label = $derived(
    app.smushing
      ? 'Smushing…'
      : !drag?.moved
      ? 'Smush'
      : passed === -1
        ? 'Unsmush'
        : passed > 0
          ? `Smush through ${names[passed - 1]}`
          : app.recipe.smush
            ? 'Drag down to smush more'
            : 'Drag down past jams',
  );
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && menu) menu = false;
  }}
/>

{#if app.doc && (app.recipe.steps.length || app.recipe.smush)}
  <div class="home" bind:this={home}>
    <div class="line" class:dragging={drag?.moved} style:transform="translateY({offset}px)">
      <span class="rule"></span>
      <button
        class="handle"
        class:up={passed === -1}
        onpointerdown={grab}
        aria-haspopup="menu"
        aria-expanded={menu}
        title={kept
          ? 'The smush line: drag down to smush the jams above it, up to unsmush; tap for a menu'
          : 'The smush line: drag down to press the jams above it into one picture; tap for a menu'}
        aria-label="Smush line"
      >
        {#if passed === -1}<UnfoldVertical size={15} strokeWidth={1.75} />{:else}<GripHorizontal size={15} strokeWidth={1.75} />{/if}
        <span>{label}</span>
      </button>
      <span class="rule"></span>
    </div>
    {#if menu}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="scrim" onclick={() => (menu = false)}></div>
      <div class="menu" role="menu" aria-label="Smush through">
        {#each ends as through, i (i)}
          <button role="menuitem" onclick={() => pick(through)}>
            <FoldVertical size={17} strokeWidth={1.75} />
            <span class="mtext">
              {#if i === ends.length - 1 && ends.length > 1}
                <span>Smush all</span>
                <span class="dim">{through} jams, through {names[i]}</span>
              {:else}
                <span>Through <span class="serif">{names[i]}</span></span>
                <span class="dim">{through === 1 ? '1 jam' : `${through} jams`}</span>
              {/if}
            </span>
          </button>
        {/each}
        {#if kept}
          <button
            role="menuitem"
            onclick={() => {
              menu = false;
              app.unsmush();
            }}
          >
            <UnfoldVertical size={17} strokeWidth={1.75} />
            <span class="mtext"><span>Unsmush</span><span class="dim">the kept jams back on top</span></span>
          </button>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* In the list's flow; the line itself moves with the finger, above the
     cards it passes. */
  .home {
    position: relative;
    z-index: 10;
    margin: -6px 0;
  }

  .line {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    will-change: transform;
  }

  .rule {
    flex: 1;
    height: 2px;
    border-radius: 1px;
    background: var(--accent-soft);
    transition: background 0.15s ease;
  }

  .dragging .rule {
    background: var(--accent);
  }

  .handle {
    flex: none;
    gap: 6px;
    min-height: 28px;
    padding: 2px 12px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 0.78rem;
    font-weight: 500;
    touch-action: none;
    cursor: grab;
    -webkit-user-select: none;
    user-select: none;
  }

  .handle:hover:not(:disabled) {
    background: var(--accent-soft);
  }

  .dragging .handle,
  .dragging .handle:hover:not(:disabled) {
    background: var(--accent);
    color: var(--bg);
    cursor: grabbing;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.25);
  }

  .scrim {
    position: fixed;
    inset: 0;
    z-index: 3;
  }

  /* Opens under the handle, as Edit mode's Smush menu opens over its bar. */
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 4;
    width: min(300px, calc(100vw - 32px));
    max-height: 60vh;
    overflow-y: auto;
    padding: 6px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--card) 97%, transparent);
    backdrop-filter: saturate(180%) blur(22px);
    box-shadow:
      0 2px 6px rgb(0 0 0 / 0.12),
      0 12px 32px rgb(0 0 0 / 0.2);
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

  .mtext {
    display: flex;
    flex-direction: column;
    min-width: 0;
    color: var(--fg);
  }

  .mtext .dim {
    font-size: 0.8rem;
  }

  @media (prefers-reduced-motion: reduce) {
    .rule {
      transition: none;
    }
  }
</style>
