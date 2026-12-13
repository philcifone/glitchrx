<script lang="ts">
  // A jam card's Toolbox: the sections that say how and where a jam
  // applies (encoding and channels, placement, and blend: opacity and
  // mask), folded under one heading so the card shows the jam's own
  // settings first. The fold came from photoRx 0.10.0's step cards, where
  // it holds opacity and mask only (Phil, 2026-12-05: the cards took too
  // much room); glitchRx's holds placement and encoding too (Phil,
  // 2026-12-06).
  //
  // Closed unless opened, and open while `held` (its mask is being edited
  // on the stage). Open state is per jam and view state only, kept by the
  // app so it survives the cards being rebuilt. The heading turns green
  // when something inside differs from a new jam's, so a closed Toolbox
  // says whether it is worth opening.
  import type { Snippet } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ToolboxIcon from '@lucide/svelte/icons/toolbox';
  import { app } from '../lib/app.svelte';

  let {
    uid,
    set,
    held,
    tag,
    children,
  }: {
    /** A word after the heading, as "group" on a group's Toolbox. */
    tag?: string;
    uid: string;
    /** Something inside differs from a new jam's. */
    set: boolean;
    /** Kept open (and the toggle disabled), as while the mask is edited. */
    held: boolean;
    children: Snippet;
  } = $props();

  const open = $derived(!!app.toolboxOpen[uid] || held);
</script>

<section class="toolbox" class:shut={!open} aria-label="Toolbox">
  <button class="head" class:set onclick={() => app.toggleToolbox(uid)} aria-expanded={open} disabled={held}>
    <ToolboxIcon size={16} strokeWidth={1.75} />
    <span class="section-label">Toolbox</span>
    {#if tag}<span class="section-label tag">· {tag}</span>{/if}
    <span class="grow"></span>
    <span class="chev" class:open><ChevronDown size={16} strokeWidth={1.75} /></span>
  </button>
  {#if open}{@render children()}{/if}
</section>

<style>
  /* Its sections bring their own hairlines and padding; shut, it is one
     quiet row. */
  .toolbox {
    border-top: var(--hairline);
    padding-top: 6px;
    display: flex;
    flex-direction: column;
  }

  .toolbox.shut {
    padding-bottom: 6px;
  }

  /* The heading is the toggle: the whole row takes the tap. */
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 2px;
    background: none;
    color: var(--fg-dim);
    border-radius: var(--radius-sm, 8px);
  }

  .head.set {
    color: var(--accent);
  }

  /* Hover only where there is a mouse: iOS keeps a tapped element
     "hovered" until the next tap elsewhere, which left it lit. */
  @media (hover: hover) {
    .head:hover:not(:disabled) {
      background: none;
      color: var(--fg);
    }

    .head.set:hover:not(:disabled) {
      color: var(--accent);
      filter: brightness(1.1);
    }
  }

  .head:disabled {
    opacity: 1;
    cursor: default;
  }

  .head .section-label {
    color: inherit;
  }

  .head .tag {
    opacity: 0.75;
  }

  .grow {
    flex: 1;
  }

  .chev {
    display: inline-flex;
    transition: transform 0.15s ease;
  }

  .chev.open {
    transform: rotate(180deg);
  }

  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
</style>
